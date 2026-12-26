//! Exercise the host-facing session with the same bounded loopback server.

use super::*;
use siftivra_api::vnext_feed::session::{ConnectionStatus, FeedSession, FeedSessionError};
use siftivra_core::vnext::feed::FeedAnchor;

pub(super) fn finish(session: &mut FeedSession, wakes: &Receiver<()>) {
    let deadline = Instant::now() + WAIT;
    while !session.poll() {
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("session publishes before deadline");
    }
}

fn source_names(session: &FeedSession) -> Vec<String> {
    session.sources().map(|source| source.id.clone()).collect()
}

#[test]
fn failed_connection_retains_current_feed_and_success_switches_directory() {
    let first = Server::start("node-a", None);
    let second = Server::start("node-b", None);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    assert_eq!(session.connection_status(), ConnectionStatus::Offline);
    assert!(session.sources().next().is_none());

    session
        .connect(first.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
    assert_eq!(source_names(&session), ["a", "b", "off"]);
    assert_eq!(first.paths(), [NODE, CATALOG]);
    assert!(session.feed().articles().is_empty());

    session
        .refresh(&first.endpoint, ["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    let previous = session.feed().articles().to_vec();
    assert_eq!(previous.len(), 3);
    let selected = previous[0].identity;
    assert!(session.select_visible("", selected));
    let anchor = FeedAnchor {
        article: selected,
        offset_px: 17,
    };
    assert!(session.set_anchor(Some(anchor)));

    assert_eq!(
        session.refresh(&second.endpoint, ["c".into()], Some(SINCE), 20),
        Err(FeedSessionError::ConnectionRequired)
    );
    assert!(second.paths().is_empty());
    assert_eq!(session.feed().articles(), previous);

    second.mode.store(NODE_UNAVAILABLE, Ordering::Release);
    session
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    assert!(matches!(
        session.connection_status(),
        ConnectionStatus::Failed(_)
    ));
    assert_eq!(second.paths(), [NODE]);
    assert_eq!(source_names(&session), ["a", "b", "off"]);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        selected
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    assert_eq!(
        session.refresh(&second.endpoint, ["c".into()], Some(SINCE), 20),
        Err(FeedSessionError::ConnectionRequired)
    );

    // Restoring the original address can still use the accepted connection.
    session
        .refresh(&first.endpoint, ["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.feed().articles(), previous);

    second.mode.store(0, Ordering::Release);
    session
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
    assert_eq!(source_names(&session), ["c", "d", "off"]);
    assert_eq!(second.paths(), [NODE, NODE, CATALOG]);
    assert!(session.feed().articles().is_empty());
    assert!(session.feed().view("").selected().is_none());
    assert_eq!(session.feed().anchor, None);

    session
        .refresh(&second.endpoint, ["c".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.feed().articles().len(), 1);
    assert_eq!(session.feed().articles()[0].observations[0].source_id, "c");
    assert_eq!(second.paths(), [NODE, NODE, CATALOG, BATCH]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn cancelled_connection_never_publishes_a_late_catalog() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let first = Server::start("node-a", None);
    let second = Server::start(
        "node-b",
        Some(Gate {
            path: NODE,
            skip: 0,
            entered,
            release: release_rx,
        }),
    );
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    session
        .connect(first.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    session
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    entered_rx.recv_timeout(WAIT).expect("second node entered");
    session.cancel();
    session
        .connect(first.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
    assert_eq!(source_names(&session), ["a", "b", "off"]);
    assert_eq!(second.paths(), [NODE]);
    assert_eq!(first.paths(), [NODE, CATALOG, NODE, CATALOG]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn busy_connection_keeps_the_last_accepted_request() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let first = Server::start("node-a", None);
    let second = Server::start(
        "node-b",
        Some(Gate {
            path: NODE,
            skip: 0,
            entered,
            release: release_rx,
        }),
    );
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    session
        .connect(first.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    session
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    entered_rx.recv_timeout(WAIT).expect("second node entered");
    session
        .connect(first.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    assert_eq!(
        session.connect(second.endpoint.clone(), "account".into(), "profile".into()),
        Err(FeedSessionError::Read(ReadError::Busy))
    );
    assert_eq!(session.connection_status(), ConnectionStatus::Connecting);
    assert_eq!(source_names(&session), ["a", "b", "off"]);
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
    assert_eq!(source_names(&session), ["a", "b", "off"]);
    assert_eq!(second.paths(), [NODE]);
    assert_eq!(first.paths(), [NODE, CATALOG, NODE, CATALOG]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn busy_refresh_keeps_the_queued_query_and_its_cached_view() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let server = Server::start(
        "node-a",
        Some(Gate {
            path: BATCH,
            skip: 2,
            entered,
            release: release_rx,
        }),
    );
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    session
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    session
        .refresh(&server.endpoint, ["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    session
        .refresh(&server.endpoint, ["b".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    let cached = session.feed().articles()[0].clone();
    session
        .refresh(&server.endpoint, ["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    entered_rx
        .recv_timeout(WAIT)
        .expect("first refresh entered");
    session
        .refresh(&server.endpoint, ["b".into()], Some(SINCE), 20)
        .unwrap();
    assert!(session.select_visible("", cached.identity));
    let anchor = FeedAnchor {
        article: cached.identity,
        offset_px: 9,
    };
    assert!(session.set_anchor(Some(anchor)));
    assert_eq!(
        session.refresh(&server.endpoint, ["a".into(), "b".into()], Some(SINCE), 20),
        Err(FeedSessionError::Read(ReadError::Busy))
    );
    assert_eq!(session.feed().articles(), std::slice::from_ref(&cached));
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        cached.identity
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Loading { retained: true }
    );
    release.send(()).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.feed().articles(), [cached]);
    assert_eq!(session.feed().anchor, Some(anchor));
    let requests = server.requests.lock().unwrap();
    let batches: Vec<Value> = requests
        .iter()
        .filter(|request| request.path == BATCH)
        .map(|request| serde_json::from_slice(&request.body).unwrap())
        .collect();
    assert_eq!(batches.len(), 4);
    assert_eq!(batches[3]["sources"], json!(["b"]));
    drop(requests);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
