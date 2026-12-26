//! Verify source update information through the native Siftivra Feed session.

use super::filters::{connect_session, refresh_session};
use super::*;
use siftivra_api::vnext_feed::session::FeedSession;
use siftivra_core::vnext::feed::{FeedSourceStatus, FeedSourceUpdate};

/// The fixture varies only source freshness and leaves the request echo intact.
pub(super) fn batch_response(mode: u8) -> (u16, Value) {
    let (status, mut body) = super::batch_response(if mode == 9 { 2 } else { 0 });
    let data = body["data"].as_array_mut().unwrap();
    match mode {
        8 => {
            // Numeric updatedTime is already milliseconds, even before 1973.
            data[0]["updatedTime"] = json!(123);
            data[1]["status"] = json!("cache");
            data[1]["updatedTime"] = json!("1970-01-01T00:00:01Z");
        }
        9 => {
            data[0]["updatedTime"] = json!(456);
            data[1]["updatedTime"] = json!(789);
        }
        10 | 11 => {
            data[1]["status"] = json!(if mode == 10 {
                "stale-cache"
            } else {
                "degraded-cache"
            });
            data[1]["updatedTime"] = json!(999);
        }
        _ => unreachable!(),
    }
    (status, body)
}

#[test]
fn source_updates_follow_only_the_accepted_snapshot() {
    let server = Server::start("node-a", None);
    let other = Server::start("node-b", None);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect_session(&mut session, &wakes, &server);
    assert!(session.feed().view("").source_updates().is_none());

    server.mode.store(8, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    let view = session.feed().view("");
    let updates = view.source_updates().unwrap();
    assert_eq!(updates.len(), 2);
    assert_eq!(
        updates["a"],
        FeedSourceUpdate {
            status: FeedSourceStatus::Fetched,
            updated_at_ms: Some(123),
        }
    );
    assert_eq!(
        updates["b"],
        FeedSourceUpdate {
            status: FeedSourceStatus::Cached,
            updated_at_ms: Some(1_000),
        }
    );
    let previous = updates.clone();
    let articles = session.feed().articles().to_vec();
    assert_eq!(articles.len(), 3);

    for mode in [3, 10, 11] {
        server.mode.store(mode, Ordering::Release);
        refresh_session(&mut session, &wakes, &server, &["a", "b"]);
        assert_eq!(session.feed().articles(), articles);
        assert_eq!(session.feed().view("").source_updates(), Some(&previous));
        let failure = if mode == 3 {
            FeedFailure::Http(503)
        } else {
            FeedFailure::Stale
        };
        assert_eq!(
            session.feed().view("").status(),
            FeedViewStatus::Failed {
                failure,
                retained: true
            }
        );
    }

    server.mode.store(9, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    let view = session.feed().view("");
    assert_eq!(view.status(), FeedViewStatus::Ready { empty: true });
    let empty = view.source_updates().unwrap();
    assert_eq!(empty["a"].status, FeedSourceStatus::Empty);
    assert_eq!(empty["a"].updated_at_ms, Some(456));
    assert_eq!(empty["b"].status, FeedSourceStatus::Empty);
    assert_eq!(empty["b"].updated_at_ms, Some(789));
    assert_eq!(session.sources().count(), 3);

    server.mode.store(0, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["b"]);
    let view = session.feed().view("");
    let single = view.source_updates().unwrap();
    assert_eq!(single.len(), 1);
    assert_eq!(single["b"].updated_at_ms, Some(SINCE));
    assert!(!single.contains_key("a"));

    connect_session(&mut session, &wakes, &other);
    assert!(session.feed().view("").source_updates().is_none());
    refresh_session(&mut session, &wakes, &other, &["c"]);
    let view = session.feed().view("");
    let other_updates = view.source_updates().unwrap();
    assert_eq!(other_updates.len(), 1);
    assert_eq!(other_updates["c"].updated_at_ms, Some(SINCE));
    assert!(!other_updates.contains_key("b"));
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
