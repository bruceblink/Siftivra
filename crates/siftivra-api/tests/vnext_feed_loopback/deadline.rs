//! Verify connection timeout preserves the previously validated scope.

use super::session::finish;
use super::*;
use siftivra_api::vnext_feed::ConnectionError;
use siftivra_api::vnext_feed::session::{ConnectionStatus, FeedSession, FeedSessionError};
use siftivra_core::vnext::feed::FeedAnchor;

#[test]
fn connection_timeout_keeps_the_previous_feed_and_retry_scope() {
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
    let (mut owner, client, wakes) = reader_with_timeout(Duration::from_secs(2));
    let mut session = FeedSession::new(client);
    session
        .connect(first.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
    session
        .refresh(&first.endpoint, ["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    finish(&mut session, &wakes);
    let previous = session.feed().articles().to_vec();
    let selected = previous[0].identity;
    assert!(session.select_visible("", selected));
    let anchor = FeedAnchor {
        article: selected,
        offset_px: 19,
    };
    assert!(session.set_anchor(Some(anchor)));

    session
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    entered_rx.recv_timeout(WAIT).expect("second node entered");
    let deadline = Instant::now() + Duration::from_secs(4);
    while !session.poll() {
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("operation deadline precedes the five-second socket budget");
    }
    assert_eq!(
        session.connection_status(),
        ConnectionStatus::Failed(ConnectionError::Timeout)
    );
    assert_eq!(second.paths(), [NODE]);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        selected
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    assert_eq!(
        session.retry(&second.endpoint),
        Err(FeedSessionError::ConnectionRequired)
    );
    release.send(()).unwrap();
    session.retry(&first.endpoint).unwrap();
    finish(&mut session, &wakes);
    assert_eq!(session.feed().articles(), previous);
    assert_eq!(
        session.feed().view("").selected().unwrap().identity,
        selected
    );
    assert_eq!(session.feed().anchor, Some(anchor));
    assert_eq!(first.paths(), [NODE, CATALOG, BATCH, BATCH]);
    assert_eq!(second.paths(), [NODE]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
