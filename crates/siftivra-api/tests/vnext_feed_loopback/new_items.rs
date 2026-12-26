//! Exercise new-article notices through the local HTTP Feed session.

use super::filters::{connect_session, refresh_session};
use super::*;
use siftivra_api::vnext_feed::session::FeedSession;
use siftivra_core::vnext::feed::{FeedAnchor, FeedColumn, FeedSourceType};

/// Modes 17 and 18 return the original and extended lists. Mode 21 returns
/// a valid empty list. Mode 22 introduces a previously unseen article.
pub(super) fn batch_response(mode: u8) -> (u16, Value) {
    let (status, mut body) = super::batch_response(if mode == 21 { 2 } else { 0 });
    if mode == 18 {
        for (index, source) in ["a", "b"].into_iter().enumerate() {
            let items = body["data"][index]["items"].as_array_mut().unwrap();
            let url = if index == 0 {
                "https://example.test/new-shared"
            } else {
                "https://EXAMPLE.test:443/new-shared"
            };
            items.push(
                json!({"id": format!("{source}-new"), "title": "Fresh topic",
                "url": url, "pubDate": SINCE + 2}),
            );
        }
        body["data"][1]["items"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": "b-new-only", "title": "Fresh topic", "url": "https://example.test/new-only",
                "pubDate": SINCE + 2
            }));
        body["meta"]["itemCount"] = json!(7);
        body["meta"]["unfilteredItemCount"] = json!(7);
    }
    if mode == 22 {
        body["data"][0]["items"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id": "a-newest", "title": "Another topic", "url": "https://example.test/newest",
                "pubDate": SINCE + 3
            }));
        body["meta"]["itemCount"] = json!(5);
        body["meta"]["unfilteredItemCount"] = json!(5);
    }
    (status, body)
}

fn count(session: &FeedSession) -> usize {
    session.feed().view("").new_items().count
}

#[test]
fn notice_counts_unique_articles_and_acknowledges_without_losing_selection() {
    let server = Server::start("node-a", None);
    server.mode.store(6, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect_session(&mut session, &wakes, &server);
    server.mode.store(17, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 0);
    let selected = session.feed().articles()[1].identity;
    assert!(session.select_visible("", selected));
    let anchor = FeedAnchor {
        article: selected,
        offset_px: 27,
    };
    assert!(session.set_anchor(Some(anchor)));

    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 2);
    assert_eq!(session.feed().selection, Some(selected));
    assert_eq!(session.feed().anchor, Some(anchor));
    let shared = session
        .feed()
        .articles()
        .iter()
        .find(|row| row.canonical_url.as_str() == "https://example.test/new-shared")
        .unwrap();
    assert_eq!(shared.observations.len(), 2);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 2);
    let first = session.feed().view("").articles().next().unwrap().identity;
    assert_eq!(
        session.acknowledge_new_items(),
        Some(FeedAnchor {
            article: first,
            offset_px: 0
        })
    );
    assert_eq!(
        session.feed().anchor,
        Some(FeedAnchor {
            article: first,
            offset_px: 0
        })
    );
    assert_eq!(session.feed().selection, Some(selected));
    assert_eq!(count(&session), 0);
    assert_eq!(session.acknowledge_new_items(), None);

    server.mode.store(17, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 0);
    server.assert_wire(&["a", "b"]);
    assert_eq!(
        server.paths().iter().filter(|path| *path == BATCH).count(),
        5
    );
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn notice_resets_on_stale_empty_or_filter_change_and_ignores_failed_reads() {
    let server = Server::start("node-a", None);
    server.mode.store(6, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect_session(&mut session, &wakes, &server);
    server.mode.store(17, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 2);
    for mode in [3, 1] {
        server.mode.store(mode, Ordering::Release);
        refresh_session(&mut session, &wakes, &server, &["a", "b"]);
        assert_eq!(count(&session), 2);
    }
    let science = FeedColumn::Named("science".into());
    let paths = server.paths();
    assert!(session.set_notice_filters("fresh", Some(&science), Some(FeedSourceType::Hottest)));
    assert!(!session.set_notice_filters(" FRESH ", Some(&science), Some(FeedSourceType::Hottest)));
    assert_eq!(
        session
            .feed()
            .view_filtered("fresh", Some(&science), Some(FeedSourceType::Hottest))
            .new_items()
            .count,
        0
    );
    assert_eq!(server.paths(), paths);
    server.mode.store(17, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(
        session
            .feed()
            .view_filtered("fresh", Some(&science), Some(FeedSourceType::Hottest))
            .new_items()
            .count,
        1
    );
    assert_eq!(count(&session), 0);
    server.assert_wire(&["a", "b"]);
    assert!(session.set_notice_filters("", None, None));
    server.mode.store(17, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 2);
    server.mode.store(10, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 0);
    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 0);
    server.mode.store(21, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 0);
    server.mode.store(18, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 0);
    server.mode.store(21, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    server.mode.store(17, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    server.mode.store(22, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(count(&session), 1);
    let other = Server::start("node-b", None);
    connect_session(&mut session, &wakes, &other);
    assert_eq!(count(&session), 0);
    refresh_session(&mut session, &wakes, &other, &["c"]);
    assert_eq!(count(&session), 0);
    assert_eq!(other.paths(), [NODE, CATALOG, BATCH]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
