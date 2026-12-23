use std::sync::mpsc;
use std::thread;

use rune::TextEdit;
use serde_json::json;
use siftivra_contract::ArticleEventResponse;

use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

use super::{history_item, wait_for_poll};

fn event_response(
    event_id: &str,
    canonical_event_id: Option<&str>,
    registered_at: u64,
    item_ids: &[&str],
    next_cursor: Option<&str>,
) -> ArticleEventResponse {
    serde_json::from_value(json!({
        "data": {
            "eventId": event_id,
            "canonicalEventId": canonical_event_id,
            "registeredAt": registered_at,
            "items": item_ids.iter().map(|id| json!({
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
            "generatedAt": 1780000000000_u64,
            "itemCount": item_ids.len(),
            "limit": 30,
            "nextCursor": next_cursor
        },
        "errors": []
    }))
    .expect("event fixture response is valid")
}

#[test]
fn history_event_detail_loads_a_validated_first_page() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-1".into(), "event".into());
    state.begin_history_event_refresh_with("history-1", |_| {
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &["event-1", "event-2"],
            Some("event-2"),
        ))
    });

    wait_for_poll(&mut state);

    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(state.history_event_id(), Some("event"));
    assert_eq!(
        state
            .history_event_items()
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["event-1", "event-2"]
    );
    assert!(!state.history_event_complete());
    assert!(state.history_event_can_load_next());
}

#[test]
fn history_event_empty_page_advances_cursor_without_fabricating_items() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-empty".into(), "event-empty".into());

    state.begin_history_event_refresh_with("history-empty", |_| {
        Ok(event_response(
            "event-empty",
            Some("canonical-empty"),
            1_780_000_000_000,
            &[],
            Some("after-empty"),
        ))
    });
    wait_for_poll(&mut state);

    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert!(state.history_event_items().is_empty());
    assert!(state.history_event_can_load_next());

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("after-empty"));
        Ok(event_response(
            "event-empty",
            Some("canonical-empty"),
            1_780_000_000_000,
            &[],
            None,
        ))
    });
    wait_for_poll(&mut state);

    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert!(state.history_event_items().is_empty());
    assert!(!state.history_event_can_load_next());
}

#[test]
fn history_event_invalid_page_is_visible_as_an_error() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-1".into(), "event".into());
    state.begin_history_event_refresh_with("history-1", |_| {
        let mut response = event_response("event", None, 1_780_000_000_000, &["event-1"], None);
        response.meta.limit = 29;
        Ok(response)
    });

    wait_for_poll(&mut state);

    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert!(state.history_event_items().is_empty());
}

#[test]
fn history_event_cursor_advances_and_identity_change_is_visible() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-1".into(), "event".into());
    state.begin_history_event_refresh_with("history-1", |_| {
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &["event-1"],
            Some("event-1"),
        ))
    });
    wait_for_poll(&mut state);

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-1"));
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &["event-2"],
            None,
        ))
    });
    wait_for_poll(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert!(state.history_event_complete());
    assert!(!state.history_event_can_load_next());
    assert_eq!(state.history_event_items().len(), 2);

    state.begin_history_event_refresh_with("history-1", |_| {
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &["event-1"],
            Some("event-1"),
        ))
    });
    wait_for_poll(&mut state);
    state.load_next_history_event_with(|_| {
        Ok(event_response(
            "event",
            Some("different-event"),
            1_780_000_000_000,
            &["event-3"],
            None,
        ))
    });
    wait_for_poll(&mut state);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert_eq!(state.history_event_items().len(), 1);
}

#[test]
fn late_history_event_result_cannot_replace_newer_event() {
    let (old_started_tx, old_started_rx) = mpsc::channel();
    let (old_release_tx, old_release_rx) = mpsc::channel();
    let (new_done_tx, new_done_rx) = mpsc::channel();
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("old-article".into(), "old-event".into());
    state
        .history_event_ids
        .insert("new-article".into(), "new-event".into());

    state.begin_history_event_refresh_with("old-article", move |_| {
        old_started_tx.send(()).expect("old event started");
        old_release_rx.recv().expect("old event release");
        Ok(event_response(
            "old-event",
            None,
            1_780_000_000_000,
            &["old-row"],
            None,
        ))
    });
    old_started_rx.recv().expect("old event started");

    state.begin_history_event_refresh_with("new-article", move |_| {
        new_done_tx.send(()).expect("new event completed");
        Ok(event_response(
            "new-event",
            None,
            1_780_000_000_000,
            &["new-row"],
            None,
        ))
    });
    new_done_rx.recv().expect("new event completed");
    wait_for_poll(&mut state);
    assert_eq!(state.history_event_items()[0].id, "new-row");

    old_release_tx.send(()).expect("release old event");
    for _ in 0..20 {
        assert!(!state.poll_remote());
        thread::yield_now();
    }
    assert_eq!(state.history_event_items()[0].id, "new-row");
}

#[test]
fn leaving_history_clears_dynamic_event_detail() {
    let mut state = State {
        workspace: Workspace::History,
        history_event_id: Some("event".into()),
        history_event_items: vec![history_item("event-row")],
        ..State::default()
    };

    state.set_workspace(Workspace::Feed);

    assert!(state.history_event_id().is_none());
    assert!(state.history_event_items().is_empty());
}
