//! Local catalog filters use the metadata attached to each accepted snapshot.

use super::session::finish;
use super::*;
use siftivra_api::vnext_feed::session::{ConnectionStatus, FeedSession};
use siftivra_core::vnext::feed::{FeedColumn, FeedSourceType};

/// Modes 6 and 7 report different metadata for the same node and sources.
pub(super) fn catalog_response(node: &str, changed: bool) -> Value {
    let (first, second) = if node == "node-b" {
        ("c", "d")
    } else {
        ("a", "b")
    };
    let source = |id: &str, column: &str, source_type: &str, disabled: bool| {
        json!({"id": id, "name": id, "interval": 120, "color": "#123456",
            "type": source_type, "disabled": disabled, "column": column})
    };
    let (first_column, first_type, second_column, second_type) = if changed {
        ("science", "realtime", "tech", "normal")
    } else {
        ("tech", "normal", "science", "hottest")
    };
    let tech_name = if changed {
        "Technology updated"
    } else {
        "Technology"
    };
    json!({
        "data": {
            "sources": [source(first, first_column, first_type, false),
                source(second, second_column, second_type, false),
                source("off", "tech", "hottest", true)],
            "columns": [{"id": "tech", "name": tech_name, "sourceIds": [first, second, "off"]},
                {"id": "science", "name": "Science", "sourceIds": [first, second]}]
        },
        "meta": {"generatedAt": SINCE, "sourceCount": 3, "disabledCount": 1,
            "redirectCount": 0, "columnCount": 2}, "errors": []
    })
}

pub(super) fn connect_session(session: &mut FeedSession, wakes: &Receiver<()>, server: &Server) {
    session
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    finish(session, wakes);
    assert_eq!(session.connection_status(), ConnectionStatus::Connected);
}

pub(super) fn refresh_session(
    session: &mut FeedSession,
    wakes: &Receiver<()>,
    server: &Server,
    sources: &[&str],
) {
    session
        .refresh(
            &server.endpoint,
            sources.iter().map(|id| (*id).to_owned()),
            Some(SINCE),
            20,
        )
        .unwrap();
    finish(session, wakes);
}

#[test]
fn local_filters_use_the_representative_and_keep_all_observations() {
    let server = Server::start("node-a", None);
    server.mode.store(6, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect_session(&mut session, &wakes, &server);
    assert!(session.feed().displayed_catalog().is_none());
    assert_eq!(server.paths(), [NODE, CATALOG]);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);

    let catalog = session.feed().displayed_catalog().unwrap();
    assert_eq!(catalog.columns["tech"], "Technology");
    assert_eq!(catalog.columns["science"], "Science");
    assert_eq!(
        catalog.sources["a"].column,
        FeedColumn::Named("tech".into())
    );
    assert_eq!(catalog.sources["a"].source_type, FeedSourceType::Normal);
    assert_eq!(
        catalog.sources["b"].column,
        FeedColumn::Named("science".into())
    );
    assert_eq!(catalog.sources["b"].source_type, FeedSourceType::Hottest);
    assert!(!catalog.sources.contains_key("off"));

    let shared = session
        .feed()
        .articles()
        .iter()
        .find(|row| row.canonical_url.as_str() == "https://example.test/shared")
        .unwrap();
    let identity = shared.identity;
    assert_eq!(
        shared
            .observations
            .iter()
            .map(|o| o.source_id.as_str())
            .collect::<Vec<_>>(),
        ["a", "b"]
    );
    let other = session
        .feed()
        .articles()
        .iter()
        .find(|row| row.canonical_url.as_str() == "https://example.test/b")
        .unwrap()
        .identity;
    let paths = server.paths();
    let tech = FeedColumn::Named("tech".into());
    let science = FeedColumn::Named("science".into());
    let view = session
        .feed()
        .view_filtered("b", Some(&tech), Some(FeedSourceType::Normal));
    assert_eq!(
        view.articles().map(|row| row.identity).collect::<Vec<_>>(),
        [identity]
    );
    assert_eq!(view.status(), FeedViewStatus::Ready { empty: false });
    assert!(session.select_visible_filtered(
        "b",
        Some(&tech),
        Some(FeedSourceType::Normal),
        identity
    ));
    assert!(!session.select_visible_filtered(
        "b",
        Some(&tech),
        Some(FeedSourceType::Normal),
        other
    ));
    let detail = session
        .feed()
        .view_filtered("b", Some(&tech), Some(FeedSourceType::Normal));
    assert_eq!(detail.selected().unwrap().observations.len(), 2);
    assert!(
        session
            .feed()
            .view_filtered("", Some(&science), Some(FeedSourceType::Normal))
            .articles()
            .next()
            .is_none()
    );
    assert!(session.select_visible_filtered(
        "",
        Some(&science),
        Some(FeedSourceType::Hottest),
        other
    ));
    assert!(session.retain_visible_selection("", Some(&tech), Some(FeedSourceType::Normal)));
    assert!(
        session
            .feed()
            .view_filtered("", Some(&tech), Some(FeedSourceType::Normal))
            .selected()
            .is_none()
    );
    assert!(!session.retain_visible_selection("", None, None));
    assert!(session.feed().view("").selected().is_none());
    assert_eq!(server.paths(), paths);
    server.assert_wire(&["a", "b"]);
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn reconnect_metadata_only_changes_a_snapshot_after_a_successful_refresh() {
    let server = Server::start("node-a", None);
    server.mode.store(6, Ordering::Release);
    let other = Server::start("node-b", None);
    other.mode.store(6, Ordering::Release);
    let (mut owner, client, wakes) = reader();
    let mut session = FeedSession::new(client);
    connect_session(&mut session, &wakes, &server);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    refresh_session(&mut session, &wakes, &server, &["b"]);
    assert_eq!(
        session.feed().displayed_catalog().unwrap().columns["tech"],
        "Technology"
    );

    server.mode.store(7, Ordering::Release);
    connect_session(&mut session, &wakes, &server);
    assert_eq!(
        session.feed().displayed_catalog().unwrap().columns["tech"],
        "Technology"
    );
    server.mode.store(3, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["b"]);
    assert_eq!(
        session.feed().view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(503),
            retained: true,
        }
    );
    assert_eq!(
        session.feed().displayed_catalog().unwrap().columns["tech"],
        "Technology"
    );
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    assert_eq!(
        session.feed().displayed_catalog().unwrap().columns["tech"],
        "Technology"
    );

    server.mode.store(7, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["a", "b"]);
    let catalog = session.feed().displayed_catalog().unwrap();
    assert_eq!(catalog.columns["tech"], "Technology updated");
    assert_eq!(
        catalog.sources["a"].column,
        FeedColumn::Named("science".into())
    );
    assert_eq!(catalog.sources["a"].source_type, FeedSourceType::Realtime);
    server.mode.store(3, Ordering::Release);
    refresh_session(&mut session, &wakes, &server, &["b"]);
    let cached = session.feed().displayed_catalog().unwrap();
    assert_eq!(cached.columns["tech"], "Technology");
    assert_eq!(cached.sources["b"].source_type, FeedSourceType::Hottest);

    connect_session(&mut session, &wakes, &other);
    assert!(session.feed().displayed_catalog().is_none());
    assert!(session.feed().articles().is_empty());
    assert_eq!(other.paths(), [NODE, CATALOG]);
    refresh_session(&mut session, &wakes, &other, &["c"]);
    let catalog = session.feed().displayed_catalog().unwrap();
    assert!(catalog.sources.contains_key("c"));
    assert!(!catalog.sources.contains_key("a"));
    session.close();
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
