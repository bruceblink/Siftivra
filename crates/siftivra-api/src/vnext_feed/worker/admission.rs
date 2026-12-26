//! Admission for reads sharing the bounded worker lane.

use std::sync::mpsc::TrySendError;

use super::*;

impl ReadClient {
    pub(super) fn submit(
        &self,
        endpoint: Option<&str>,
        make: impl FnOnce(RequestId) -> Command,
    ) -> Result<RequestId, ReadError> {
        self.submit_until(endpoint, None, make).map(|(id, _)| id)
    }

    /// A continuation uses the original operation's deadline. Rejected work
    /// leaves the active request and its result unchanged.
    pub(super) fn submit_until(
        &self,
        endpoint: Option<&str>,
        deadline: Option<Instant>,
        make: impl FnOnce(RequestId) -> Command,
    ) -> Result<(RequestId, Instant), ReadError> {
        let mut state = lock(&self.mailbox);
        let sender = state.commands.as_ref().ok_or(ReadError::Closed)?;
        if state.stopped {
            return Err(ReadError::WorkerStopped);
        }
        let now = Instant::now();
        let deadline = match deadline {
            Some(deadline) if now >= deadline => return Err(ReadError::DeadlineElapsed),
            Some(deadline) => deadline,
            None => now
                .checked_add(state.timeout)
                .ok_or(ReadError::TimeoutOverflow)?,
        };
        if let Some(delay) = endpoint.and_then(|endpoint| state.retry.remaining(endpoint, now)) {
            return Err(ReadError::RetryAfter(delay));
        }
        let id = RequestId::new(next_id().ok_or(ReadError::IdExhausted)?);
        match sender.try_send(QueuedCommand {
            command: make(id),
            deadline,
        }) {
            Ok(()) => {
                state.active = Some(id);
                state.result = None;
                Ok((id, deadline))
            }
            Err(TrySendError::Full(_)) => Err(ReadError::Busy),
            Err(TrySendError::Disconnected(_)) => Err(ReadError::WorkerStopped),
        }
    }
}
