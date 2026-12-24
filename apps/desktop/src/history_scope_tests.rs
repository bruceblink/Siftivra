use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rune::TextEdit;
use serde_json::json;
use siftivra_contract::ArticleEventResponse;
use siftivra_core::feed::FeedItem;

use crate::feed::FeedStatus;
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::{State, Workspace};

fn history_item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        format!("History {id}"),
        format!("https://example.test/{id}"),
        "2026-12-20T03:00:00Z",
        "history-source",
    )
}

fn event_response(
    event_id: &str,
    items: &[&str],
    next_cursor: Option<&str>,
) -> ArticleEventResponse {
    serde_json::from_value(json!({
        "data": {
            "eventId": event_id,
            "canonicalEventId": "canonical-event",
            "registeredAt": 1_780_000_000_000_u64,
            "items": items.iter().map(|id| json!({
                "articleKey": id,
                "canonicalUrl": format!("https://example.test/{id}"),
                "title": format!("Event article {id}"),
                "sourceIds": ["history-source"],
                "item": {
                    "id": id,
                    "title": format!("Event article {id}"),
                    "url": format!("https://example.test/{id}")
                }
            })).collect::<Vec<_>>()
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "itemCount": items.len(),
            "limit": 30,
            "nextCursor": next_cursor
        },
        "errors": []
    }))
    .expect("history event fixture is valid")
}

fn poll_until_ready(state: &mut State) {
    for _ in 0..100 {
        if state.poll_remote() {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("the local history worker did not complete within 100 ms");
}

#[test]
fn history_search_response_is_discarded_after_endpoint_changes() {
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let existing_item = history_item("existing-history-result");
    let mut state = State {
        remote_base_url: TextEdit::new("https://service-a.example"),
        history_query: TextEdit::new("rust"),
        workspace: Workspace::History,
        feed_items: vec![existing_item.clone()],
        ..State::default()
    };

    state.begin_history_refresh_with("systems", move |base_url, query| {
        assert_eq!(base_url, "https://service-a.example");
        assert_eq!(query, "systems");
        started_tx.send(()).expect("search worker starts");
        release_rx.recv().expect("search worker release");
        Ok(vec![history_item("stale-history-result")])
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("search worker started");

    state.remote_base_url = TextEdit::new("https://service-b.example");
    release_tx.send(()).expect("release search worker");
    poll_until_ready(&mut state);

    assert_eq!(state.feed_items, [existing_item]);
    assert_eq!(state.history_query.text, "systems");
    assert!(matches!(
        state.status,
        FeedStatus::HistoryError(ref message) if message.contains("search again")
    ));
    assert!(state.history_event_ids.is_empty());
}

#[test]
fn history_event_first_page_requires_the_search_endpoint() {
    let existing_event_item = history_item("existing-event-row");
    let (unexpected_call_tx, unexpected_call_rx) = mpsc::channel();
    let mut state = State {
        remote_base_url: TextEdit::new("https://service-b.example"),
        workspace: Workspace::History,
        history_results_base_url: Some("https://service-a.example".to_owned()),
        history_results_node: Some(crate::history_tests::test_node("https://service-a.example")),
        history_event_items: vec![existing_event_item.clone()],
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-article".into(), "registered-event".into());

    state.begin_history_event_refresh_with("history-article", move |_| {
        let _ = unexpected_call_tx.send(());
        panic!("the first event page must not run against another endpoint");
    });

    assert!(unexpected_call_rx.try_recv().is_err());
    assert_eq!(state.history_event_items(), [existing_event_item]);
    assert!(matches!(
        state.status,
        FeedStatus::HistoryEventError(ref message) if message.contains("search again")
    ));

    state.remote_base_url = TextEdit::new("https://service-a.example/");
    state.begin_history_event_refresh_with("history-article", |_| {
        Ok(event_response("registered-event", &["event-row-one"], None))
    });
    poll_until_ready(&mut state);
    assert_eq!(state.history_event_items()[0].id, "event-row-one");
}

#[test]
fn history_event_next_page_requires_the_search_endpoint() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://service-a.example"),
        workspace: Workspace::History,
        history_results_base_url: Some("https://service-a.example".to_owned()),
        history_results_node: Some(crate::history_tests::test_node("https://service-a.example")),
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-article".into(), "registered-event".into());
    state.begin_history_event_refresh_with("history-article", |_| {
        Ok(event_response(
            "registered-event",
            &["event-row-one"],
            Some("event-row-one"),
        ))
    });
    poll_until_ready(&mut state);
    assert_eq!(state.history_event_items().len(), 1);

    state.remote_base_url = TextEdit::new("https://service-b.example");
    let (unexpected_call_tx, unexpected_call_rx) = mpsc::channel();
    state.load_next_history_event_with(move |_| {
        let _ = unexpected_call_tx.send(());
        panic!("a cursor request must not run against a different endpoint");
    });

    assert!(unexpected_call_rx.try_recv().is_err());
    assert_eq!(state.history_event_items().len(), 1);
    assert!(matches!(
        state.status,
        FeedStatus::HistoryEventError(ref message) if message.contains("search again")
    ));

    state.remote_base_url = TextEdit::new("https://service-a.example/");
    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-row-one"));
        Ok(event_response("registered-event", &["event-row-two"], None))
    });
    poll_until_ready(&mut state);
    assert!(state.history_event_complete());
    assert_eq!(state.history_event_items().len(), 2);
}

#[test]
fn in_flight_history_event_page_is_discarded_after_endpoint_changes() {
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let mut state = State {
        remote_base_url: TextEdit::new("https://service-a.example"),
        workspace: Workspace::History,
        history_results_base_url: Some("https://service-a.example".to_owned()),
        history_results_node: Some(crate::history_tests::test_node("https://service-a.example")),
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-article".into(), "registered-event".into());

    state.begin_history_event_refresh_with("history-article", |_| {
        Ok(event_response(
            "registered-event",
            &["existing-event-row"],
            Some("existing-event-row"),
        ))
    });
    poll_until_ready(&mut state);

    state.load_next_history_event_with(move |request| {
        assert_eq!(request.after.as_deref(), Some("existing-event-row"));
        started_tx.send(()).expect("event worker starts");
        release_rx.recv().expect("event worker release");
        Ok(event_response(
            "registered-event",
            &["stale-event-row"],
            None,
        ))
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("event worker started");

    state.remote_base_url = TextEdit::new("https://service-b.example");
    release_tx.send(()).expect("release event worker");
    poll_until_ready(&mut state);

    assert_eq!(state.history_event_items()[0].id, "existing-event-row");
    assert_eq!(state.history_event_items().len(), 1);
    assert!(matches!(
        state.status,
        FeedStatus::HistoryEventError(ref message) if message.contains("search again")
    ));
    assert!(!state.history_event_complete());

    state.remote_base_url = TextEdit::new("https://service-a.example");
    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("existing-event-row"));
        Ok(event_response("registered-event", &["event-row-two"], None))
    });
    poll_until_ready(&mut state);
    assert!(state.history_event_complete());
    assert_eq!(state.history_event_items().len(), 2);
}

#[test]
fn replacing_history_results_with_another_feed_clears_event_scope() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://service-a.example"),
        workspace: Workspace::History,
        history_results_base_url: Some("https://service-a.example".to_owned()),
        history_results_node: Some(crate::history_tests::test_node("https://service-a.example")),
        history_event_id: Some("registered-event".to_owned()),
        history_event_items: vec![history_item("old-event-row")],
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-article".into(), "registered-event".into());

    state.apply_remote_result(Ok(RemoteFeedResult::Complete(vec![history_item(
        "feed-row",
    )])));

    assert!(state.history_results_base_url.is_none());
    assert!(state.history_event_ids.is_empty());
    assert!(state.history_event_items().is_empty());
    assert_eq!(state.feed_items[0].id, "feed-row");
}

#[test]
fn offline_history_fixture_has_no_remote_event_endpoint() {
    let (request_tx, request_rx) = mpsc::channel();
    let mut state = State::default();

    crate::history_state::history_fixture_scene(&mut state);
    assert!(state.history_results_base_url.is_none());
    state.begin_history_event_refresh_with("history-fixture-article", move |_| {
        let _ = request_tx.send(());
        panic!("offline fixture event must not start a remote request");
    });

    assert!(request_rx.try_recv().is_err());
    assert_eq!(
        state.history_event_items()[0].id,
        "history-fixture-event-item"
    );
    assert!(matches!(
        state.status,
        FeedStatus::HistoryEventError(ref message) if message.contains("search the selected history service")
    ));

    state.set_workspace(Workspace::Feed);
    assert!(state.history_event_ids.is_empty());
    assert!(state.history_results_base_url.is_none());
}
