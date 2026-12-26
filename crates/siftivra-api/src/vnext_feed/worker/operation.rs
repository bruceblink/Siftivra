//! Execute one owned read using the deadline assigned at admission.

use siftivra_core::vnext::feed::FeedFailure;

use super::super::diagnostics;
use super::*;

pub(super) fn execute<T: RedirectFreeTransport>(
    transport: &mut T,
    command: Command,
    mailbox: &Mutex<Mailbox>,
    deadline: Instant,
    endpoint: Option<&str>,
) -> Option<ReadOutcome> {
    let id = command.id();
    if Instant::now() >= deadline {
        return Some(expired_before_dispatch(command));
    }
    let delay =
        endpoint.and_then(|endpoint| lock(mailbox).retry.remaining(endpoint, Instant::now()));
    if let Some(delay) = delay {
        return Some(delayed_before_dispatch(command, delay));
    }
    match command {
        Command::Connect {
            endpoint,
            account,
            profile,
            ..
        } => Some(ReadOutcome::Connected(FeedConnection::connect(
            transport,
            &endpoint,
            &account,
            &profile,
            id,
            RequestId::new(id.get() + 1),
        ))),
        Command::Fetch {
            connection, ticket, ..
        } => {
            let result = match connection.fetch_read(transport, &ticket, id) {
                Ok(read) => match PreparedFeedRead::prepare(&ticket, read, || {
                    current(mailbox, id) && Instant::now() < deadline
                }) {
                    Some(result) => result,
                    None if current(mailbox, id) => Err(FeedFailure::Timeout.into()),
                    None => return None,
                },
                Err(error) => Err(error),
            };
            Some(ReadOutcome::Feed { ticket, result })
        }
        Command::History { prepared, .. } => {
            Some(ReadOutcome::History(prepared.execute(transport, id)))
        }
    }
}

fn delayed_before_dispatch(command: Command, delay: Duration) -> ReadOutcome {
    match command {
        Command::History { .. } => ReadOutcome::History(Err(HistoryFailure::RetryAfter(delay))),
        Command::Connect { .. } => ReadOutcome::Connected(Err(ConnectionError::RetryAfter(delay))),
        Command::Fetch { ticket, .. } => {
            let query = ticket.query();
            let mut problem = FeedProblem::from(FeedFailure::RetryAfter(delay));
            diagnostics::incomplete_batches(
                &mut problem.sources,
                query,
                query.sources.iter().cloned(),
                false,
            );
            ReadOutcome::Feed {
                ticket,
                result: Err(problem),
            }
        }
    }
}

fn expired_before_dispatch(command: Command) -> ReadOutcome {
    match command {
        Command::History { .. } => ReadOutcome::History(Err(HistoryFailure::Timeout)),
        Command::Connect { .. } => ReadOutcome::Connected(Err(ConnectionError::Timeout)),
        Command::Fetch { ticket, .. } => {
            let query = ticket.query();
            let mut problem = FeedProblem::from(FeedFailure::Timeout);
            diagnostics::incomplete_batches(
                &mut problem.sources,
                query,
                query.sources.iter().cloned(),
                false,
            );
            ReadOutcome::Feed {
                ticket,
                result: Err(problem),
            }
        }
    }
}

/// Return the original allocation for release after the mailbox lock.
pub(super) fn expire_success(outcome: ReadOutcome) -> (ReadOutcome, Option<ReadOutcome>) {
    let timeout = match &outcome {
        ReadOutcome::History(Ok(_)) => ReadOutcome::History(Err(HistoryFailure::Timeout)),
        ReadOutcome::Connected(Ok(_)) => ReadOutcome::Connected(Err(ConnectionError::Timeout)),
        ReadOutcome::Feed {
            ticket,
            result: Ok(_),
        } => ReadOutcome::Feed {
            ticket: ticket.clone(),
            result: Err(FeedFailure::Timeout.into()),
        },
        _ => return (outcome, None),
    };
    (timeout, Some(outcome))
}
