use std::sync::mpsc::{Receiver, Sender};

use serde_json::{Value, json};
use siftivra_core::vnext::feed::{FeedApplication, FeedApply};

use super::*;
use crate::vnext_feed::test_support;
use crate::{
    FixtureTransport, HttpMethod, HttpRequest, HttpResponse, HttpTransport, TransportError,
};

const WAIT: Duration = Duration::from_secs(5);

/// The first request stops at a channel barrier. The test decides when the
/// transport can return, so cancellation is exercised during a real send.
struct BlockFirst {
    inner: FixtureTransport,
    entered: Sender<String>,
    release: Option<Receiver<()>>,
}

impl HttpTransport for BlockFirst {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl RedirectFreeTransport for BlockFirst {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.entered.send(request.url.clone()).unwrap();
        if let Some(release) = self.release.take() {
            release.recv().unwrap();
        }
        self.inner.send_without_redirects(request)
    }
}

fn wake_channel() -> (Arc<dyn Fn() + Send + Sync>, Receiver<()>) {
    let (sender, receiver) = mpsc::channel();
    (
        Arc::new(move || {
            let _ = sender.send(());
        }),
        receiver,
    )
}

fn connect(client: &ReadClient) -> Result<RequestId, ReadError> {
    client.connect(
        "https://fixture.test".into(),
        "account".into(),
        "profile".into(),
    )
}

#[test]
fn connected_feed_runs_on_the_owned_lane() {
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(test_support::transport("node-a"), wake).unwrap();
    let client = owner.client();
    let id = connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let event = client.poll().unwrap();
    assert_eq!(event.request_id, id);
    let ReadOutcome::Connected(Ok(connection)) = event.outcome else {
        panic!("connection failed");
    };
    let query = connection.query(["a".to_owned()], None, 20).unwrap();
    let mut app = FeedApplication::default();
    let ticket = app.start(query).unwrap();
    let id = client.fetch(connection, ticket.clone()).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let event = client.poll().unwrap();
    assert_eq!(event.request_id, id);
    let ReadOutcome::Feed { ticket, result } = event.outcome else {
        panic!("expected a feed result");
    };
    assert_eq!(
        app.apply_prepared_read(&ticket, result, Arc::default()),
        FeedApply::Applied
    );
    assert!(!app.articles().is_empty());
    assert!(client.poll().is_none());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
    assert_eq!(connect(&client), Err(ReadError::Closed));
}

#[test]
fn cancel_after_publication_discards_result_and_allows_next_request() {
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(test_support::transport("node-a"), wake).unwrap();
    let client = owner.client();
    let old = connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    client.cancel();
    assert!(client.poll().is_none());
    let next = connect(&client).unwrap();
    assert_ne!(old, next);
    wakes.recv_timeout(WAIT).unwrap();
    let event = client.poll().unwrap();
    assert_eq!(event.request_id, next);
    assert!(matches!(event.outcome, ReadOutcome::Connected(Ok(_))));
    assert!(client.poll().is_none());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn superseding_blocked_request_publishes_only_the_new_result() {
    let (entered, requests) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(
        BlockFirst {
            inner: test_support::transport("node-a"),
            entered,
            release: Some(blocked),
        },
        wake,
    )
    .unwrap();
    let client = owner.client();
    let old = connect(&client).unwrap();
    assert!(
        requests
            .recv_timeout(WAIT)
            .unwrap()
            .ends_with("/api/v1/node")
    );
    let next = connect(&client).unwrap();
    assert_ne!(old, next);
    release.send(()).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let event = client.poll().unwrap();
    assert_eq!(event.request_id, next);
    assert!(matches!(event.outcome, ReadOutcome::Connected(Ok(_))));
    assert!(
        requests
            .recv_timeout(WAIT)
            .unwrap()
            .ends_with("/api/v1/node")
    );
    assert!(
        requests
            .recv_timeout(WAIT)
            .unwrap()
            .ends_with("/api/v1/sources")
    );
    assert!(requests.try_recv().is_err());
    assert!(wakes.try_recv().is_err());
    assert!(client.poll().is_none());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

/// Supplies a large synthetic catalog and blocks the first batch until the
/// caller cancels. All sends are observed before the fixture handles them.
struct BlockFirstBatch {
    inner: FixtureTransport,
    sends: Sender<RequestId>,
    release: Option<Receiver<()>>,
}

impl HttpTransport for BlockFirstBatch {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl RedirectFreeTransport for BlockFirstBatch {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.sends.send(request.request_id).unwrap();
        if request.method != HttpMethod::Post {
            return self.inner.send_without_redirects(request);
        }
        if let Some(release) = self.release.take() {
            release.recv_timeout(WAIT).unwrap();
        }
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        let sources = payload["sources"].as_array().unwrap();
        let data: Vec<_> = sources
            .iter()
            .map(|id| json!({"id": id, "status": "empty", "updatedTime": 1797000000000_u64, "items": []}))
            .collect();
        let response = json!({
            "data": data,
            "meta": {"generatedAt": 1797000000000_u64, "requestedSourceCount": sources.len(),
                "resolvedSourceCount": sources.len(), "partial": false, "omittedSourceIds": [],
                "itemCount": 0, "unfilteredItemCount": 0,
                "filters": {"sourceIds": sources, "columns": [], "types": [], "limit": 20}},
            "errors": []
        });
        Ok(HttpResponse {
            request_id: request.request_id,
            status: 200,
            headers: Default::default(),
            body: serde_json::to_vec(&response).unwrap(),
        })
    }
}

fn batch_transport(
    sends: Sender<RequestId>,
    release: Option<Receiver<()>>,
) -> (BlockFirstBatch, Vec<String>) {
    let sources: Vec<_> = (0..201).map(|index| format!("source-{index:03}")).collect();
    let catalog_sources: Vec<_> = sources
        .iter()
        .map(|id| json!({"id": id, "name": id, "interval": 120, "color": "#123456", "type": "normal", "disabled": false}))
        .collect();
    let catalog = json!({
        "data": {"sources": catalog_sources, "columns": []},
        "meta": {"generatedAt": 1797000000000_u64, "sourceCount": sources.len(),
            "disabledCount": 0, "redirectCount": 0, "columnCount": 0},
        "errors": []
    });
    (
        BlockFirstBatch {
            inner: test_support::transport("node-a").sources(serde_json::to_vec(&catalog).unwrap()),
            sends,
            release,
        },
        sources,
    )
}

#[test]
fn closing_during_first_batch_stops_later_wire_requests() {
    let (sends, requests) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (transport, sources) = batch_transport(sends, Some(blocked));
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(transport, wake).unwrap();
    let client = owner.client();
    connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let ReadOutcome::Connected(Ok(connection)) = client.poll().unwrap().outcome else {
        panic!("connection failed");
    };
    requests.recv_timeout(WAIT).unwrap();
    requests.recv_timeout(WAIT).unwrap();
    let mut app = FeedApplication::default();
    let ticket = app
        .start(connection.query(sources, None, 20).unwrap())
        .unwrap();
    let request = client.fetch(connection, ticket).unwrap();
    assert_eq!(requests.recv_timeout(WAIT).unwrap(), request);

    client.close();
    release.send(()).unwrap();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
    assert!(requests.try_recv().is_err());
    assert!(wakes.try_recv().is_err());
    assert!(client.poll().is_none());
    assert!(app.articles().is_empty());
}

#[test]
fn superseded_feed_read_never_publishes_and_latest_read_is_reaped() {
    let (sends, requests) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (transport, sources) = batch_transport(sends, Some(blocked));
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(transport, wake).unwrap();
    let client = owner.client();
    connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let ReadOutcome::Connected(Ok(connection)) = client.poll().unwrap().outcome else {
        panic!("connection failed");
    };
    requests.recv_timeout(WAIT).unwrap();
    requests.recv_timeout(WAIT).unwrap();

    let mut app = FeedApplication::default();
    let old = app
        .start(connection.query([sources[0].clone()], None, 20).unwrap())
        .unwrap();
    let old_id = client.fetch(connection.clone(), old).unwrap();
    assert_eq!(requests.recv_timeout(WAIT).unwrap(), old_id);
    let latest = app
        .start(connection.query([sources[1].clone()], None, 20).unwrap())
        .unwrap();
    let latest_id = client.fetch(connection, latest.clone()).unwrap();
    release.send(()).unwrap();

    wakes.recv_timeout(WAIT).unwrap();
    let event = client.poll().unwrap();
    assert_eq!(event.request_id, latest_id);
    let ReadOutcome::Feed { ticket, result } = event.outcome else {
        panic!("expected the latest feed result");
    };
    assert_eq!(ticket, latest);
    assert_eq!(
        app.apply_prepared_read(&ticket, result, Arc::default()),
        FeedApply::Applied
    );
    let view = app.view("");
    let updates = view.source_updates().unwrap();
    assert!(updates.contains_key(&sources[1]));
    assert!(!updates.contains_key(&sources[0]));
    assert_eq!(requests.recv_timeout(WAIT).unwrap(), latest_id);
    assert!(requests.try_recv().is_err());
    assert!(wakes.try_recv().is_err());
    assert!(client.poll().is_none());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn batched_reads_use_distinct_reserved_ids() {
    let (sends, requests) = mpsc::channel();
    let (transport, sources) = batch_transport(sends, None);
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(transport, wake).unwrap();
    let client = owner.client();
    let connect_id = connect(&client).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let ReadOutcome::Connected(Ok(connection)) = client.poll().unwrap().outcome else {
        panic!("connection failed");
    };
    assert_eq!(requests.recv_timeout(WAIT).unwrap(), connect_id);
    assert_eq!(
        requests.recv_timeout(WAIT).unwrap().get(),
        connect_id.get() + 1
    );

    let mut app = FeedApplication::default();
    let ticket = app
        .start(connection.query(sources, None, 20).unwrap())
        .unwrap();
    let fetch_id = client.fetch(connection, ticket.clone()).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let ReadOutcome::Feed { ticket, result } = client.poll().unwrap().outcome else {
        panic!("expected a feed result");
    };
    assert_eq!(
        app.apply_prepared_read(&ticket, result, Arc::default()),
        FeedApply::Applied
    );
    for offset in 0..3 {
        assert_eq!(
            requests.recv_timeout(WAIT).unwrap().get(),
            fetch_id.get() + offset
        );
    }
    let next_id = connect(&client).unwrap();
    assert!(next_id.get() >= fetch_id.get() + MAX_FEED_WIRE_REQUESTS as u64);
    wakes.recv_timeout(WAIT).unwrap();
    assert!(matches!(
        client.poll().unwrap().outcome,
        ReadOutcome::Connected(Ok(_))
    ));
    assert_eq!(requests.recv_timeout(WAIT).unwrap(), next_id);
    assert_eq!(
        requests.recv_timeout(WAIT).unwrap().get(),
        next_id.get() + 1
    );
    assert!(requests.try_recv().is_err());
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn dropping_blocked_owner_keeps_slot_until_coordinator_joins() {
    let registry = registry();
    let (entered, requests) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (wake, wakes) = wake_channel();
    let first = ReadOwner::spawn_in(
        BlockFirst {
            inner: test_support::transport("node-a"),
            entered,
            release: Some(blocked),
        },
        Arc::clone(&wake),
        Arc::clone(&registry),
    )
    .unwrap();
    let client = first.client();
    connect(&client).unwrap();
    requests.recv_timeout(WAIT).unwrap();
    drop(first);
    assert_eq!(connect(&client), Err(ReadError::Closed));
    let mut second = ReadOwner::spawn_in(
        test_support::transport("node-b"),
        Arc::clone(&wake),
        Arc::clone(&registry),
    )
    .unwrap();
    assert!(matches!(
        ReadOwner::spawn_in(
            test_support::transport("node-c"),
            wake,
            Arc::clone(&registry)
        ),
        Err(ReadError::Capacity)
    ));
    release.send(()).unwrap();
    let deadline = Instant::now() + WAIT;
    while owners(&registry)
        .iter()
        .filter(|slot| slot.is_some())
        .count()
        != 1
    {
        assert!(
            Instant::now() < deadline,
            "cleanup coordinator did not join"
        );
        thread::yield_now();
    }
    assert!(requests.try_recv().is_err());
    assert!(wakes.try_recv().is_err());
    assert!(client.poll().is_none());
    assert_eq!(second.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn close_during_node_discovery_stops_catalog_and_keeps_timed_out_handle() {
    let (entered, requests) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (wake, wakes) = wake_channel();
    let mut owner = ReadOwner::spawn(
        BlockFirst {
            inner: test_support::transport("node-a"),
            entered,
            release: Some(blocked),
        },
        wake,
    )
    .unwrap();
    let client = owner.client();
    connect(&client).unwrap();
    assert!(
        requests
            .recv_timeout(WAIT)
            .unwrap()
            .ends_with("/api/v1/node")
    );
    client.close();
    let expired = Instant::now();
    assert_eq!(owner.reap_until(expired), ReadReap::TimedOut);
    // A repeated cleanup cannot extend the original deadline.
    assert_eq!(owner.reap_until(expired + WAIT), ReadReap::TimedOut);
    assert_eq!(owner.deadline, Some(expired));
    release.send(()).unwrap();
    let deadline = Instant::now() + WAIT;
    while owner.reap_until(expired) == ReadReap::TimedOut {
        assert!(Instant::now() < deadline);
        thread::yield_now();
    }
    assert!(requests.try_recv().is_err());
    assert!(wakes.try_recv().is_err());
    assert!(client.poll().is_none());
}

#[test]
fn queue_full_preserves_the_accepted_request_and_close_is_lane_local() {
    let (entered, requests) = mpsc::channel();
    let (release, blocked) = mpsc::channel();
    let (wake, wakes) = wake_channel();
    let mut first = ReadOwner::spawn(
        BlockFirst {
            inner: test_support::transport("node-a"),
            entered,
            release: Some(blocked),
        },
        wake,
    )
    .unwrap();
    let (other_wake, other_wakes) = wake_channel();
    let mut second = ReadOwner::spawn(test_support::transport("node-b"), other_wake).unwrap();
    let client = first.client();
    connect(&client).unwrap();
    requests.recv_timeout(WAIT).unwrap();
    let queued = connect(&client).unwrap();
    assert_eq!(connect(&client), Err(ReadError::Busy));
    first.client().close();
    let other = connect(&second.client()).unwrap();
    other_wakes.recv_timeout(WAIT).unwrap();
    assert_eq!(second.client().poll().unwrap().request_id, other);
    release.send(()).unwrap();
    assert_eq!(first.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
    assert!(client.poll().is_none());
    assert!(wakes.try_recv().is_err());
    assert_ne!(queued, other);
    assert_eq!(second.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn shared_registry_keeps_its_two_slots_until_join() {
    let registry = registry();
    let (wake, _) = wake_channel();
    let mut first = ReadOwner::spawn_in(
        test_support::transport("node-a"),
        Arc::clone(&wake),
        Arc::clone(&registry),
    )
    .unwrap();
    let mut second = ReadOwner::spawn_in(
        test_support::transport("node-b"),
        Arc::clone(&wake),
        Arc::clone(&registry),
    )
    .unwrap();
    assert!(matches!(
        ReadOwner::spawn_in(
            test_support::transport("node-c"),
            wake,
            Arc::clone(&registry)
        ),
        Err(ReadError::Capacity)
    ));
    first.client().close();
    assert!(owners(&registry).iter().all(Option::is_some));
    assert_eq!(first.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
    assert_eq!(second.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
    assert!(owners(&registry).iter().all(Option::is_none));
}

mod deadline;
mod panic;
