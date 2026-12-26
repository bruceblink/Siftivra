use siftivra_core::vnext::feed::{FeedFailure, SourceFailureReason};

use super::*;

/// Record the deadline passed to each wire request without changing the
/// fixture's response behavior.
struct DeadlineProbe {
    inner: BlockFirstBatch,
    deadlines: Sender<(RequestId, Instant)>,
}

impl HttpTransport for DeadlineProbe {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl RedirectFreeTransport for DeadlineProbe {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.inner.send_without_redirects(request)
    }

    fn send_without_redirects_until(
        &mut self,
        request: HttpRequest,
        deadline: Instant,
    ) -> Result<HttpResponse, TransportError> {
        self.deadlines.send((request.request_id, deadline)).unwrap();
        self.inner.send_without_redirects_until(request, deadline)
    }
}

#[test]
fn all_wire_requests_share_the_operation_deadline() {
    let (sends, _requests) = mpsc::channel();
    let (inner, sources) = batch_transport(sends, None);
    let (record, deadlines) = mpsc::channel();
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn_with_timeout(
        DeadlineProbe {
            inner,
            deadlines: record,
        },
        wake,
        WAIT,
    )
    .unwrap();
    let client = owner.client();
    let id = connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let ReadOutcome::Connected(Ok(connection)) = client.poll().unwrap().outcome else {
        panic!("connection failed");
    };
    let first = deadlines.recv_timeout(WAIT).unwrap();
    let second = deadlines.recv_timeout(WAIT).unwrap();
    assert_eq!(first.0, id);
    assert_eq!(second.0.get(), id.get() + 1);
    assert_eq!(first.1, second.1);

    let mut app = FeedApplication::default();
    let ticket = app
        .start(connection.query(sources, None, 20).unwrap())
        .unwrap();
    let id = client.fetch(connection, ticket).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    assert_eq!(client.poll().unwrap().request_id, id);
    let batches: Vec<_> = (0..3)
        .map(|_| deadlines.recv_timeout(WAIT).unwrap())
        .collect();
    assert!(
        batches
            .iter()
            .all(|(_, deadline)| *deadline == batches[0].1)
    );
    for (index, (request_id, _)) in batches.iter().enumerate() {
        assert_eq!(request_id.get(), id.get() + index as u64);
    }
    assert!(deadlines.try_recv().is_err());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn zero_budget_sends_nothing_and_reports_all_sources_not_requested() {
    let (sends, _requests) = mpsc::channel();
    let (mut fixture, sources) = batch_transport(sends, None);
    let connection = FeedConnection::connect(
        &mut fixture,
        "https://fixture.test",
        "account",
        "profile",
        RequestId::new(100),
        RequestId::new(101),
    )
    .unwrap();
    let (sends, _requests) = mpsc::channel();
    let (inner, _) = batch_transport(sends, None);
    let (record, deadlines) = mpsc::channel();
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn_with_timeout(
        DeadlineProbe {
            inner,
            deadlines: record,
        },
        wake,
        Duration::ZERO,
    )
    .unwrap();
    let client = owner.client();
    connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    assert!(matches!(
        client.poll().unwrap().outcome,
        ReadOutcome::Connected(Err(ConnectionError::Timeout))
    ));

    let mut app = FeedApplication::default();
    let ticket = app
        .start(
            connection
                .query(sources.into_iter().take(2), None, 20)
                .unwrap(),
        )
        .unwrap();
    client.fetch(connection, ticket).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let ReadOutcome::Feed {
        result: Err(problem),
        ..
    } = client.poll().unwrap().outcome
    else {
        panic!("expected timeout");
    };
    assert_eq!(problem.failure, FeedFailure::Timeout);
    assert_eq!(problem.sources.len(), 2);
    assert!(
        problem
            .sources
            .iter()
            .all(|source| source.reason == SourceFailureReason::NotRequested)
    );
    assert!(deadlines.try_recv().is_err());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
