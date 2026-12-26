use std::io::Write;
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;

use rune::TextEdit;
use serde_json::json;
use siftivra_contract::ArticleEventResponse;

use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

use super::{history_item, read_http_request, wait_for_poll, write_event_response};

pub(super) fn event_response(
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

fn visible_event_ids(state: &State) -> Vec<String> {
    state
        .history_event_visible_items()
        .iter()
        .map(|item| item.id.clone())
        .collect()
}

fn start_identity_change_fixture() -> (String, mpsc::Receiver<Vec<u8>>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind event fixture");
    let address = listener.local_addr().expect("event fixture address");
    let (request_tx, request_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        let responses = [
            Ok(event_response(
                "event",
                Some("canonical-event"),
                1_780_000_000_000,
                &[
                    "event-01", "event-02", "event-03", "event-04", "event-05", "event-06",
                ],
                Some("event-06"),
            )),
            Ok(event_response(
                "event",
                Some("changed-event"),
                1_780_000_000_000,
                &["event-03"],
                None,
            )),
            Err(503_u16),
            Ok(event_response(
                "event",
                Some("refreshed-event"),
                1_780_000_000_001,
                &["event-09"],
                None,
            )),
        ];
        for response in responses {
            let (mut stream, _) = crate::remote_transport_tests::accept_business(&listener);
            request_tx
                .send(read_http_request(&mut stream))
                .expect("event request receiver");
            match response {
                Ok(response) => write_event_response(&mut stream, &response),
                Err(status) => stream
                    .write_all(format!("HTTP/1.1 {status} Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").as_bytes())
                    .expect("write event failure response"),
            }
        }
    });
    (format!("http://{address}"), request_rx, server)
}

#[test]
fn history_event_detail_loads_a_validated_first_page() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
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
fn loaded_event_pages_remain_reachable_through_four_row_slices() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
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
            &[
                "event-01", "event-02", "event-03", "event-04", "event-05", "event-06",
            ],
            Some("event-06"),
        ))
    });
    wait_for_poll(&mut state);

    assert_eq!(
        visible_event_ids(&state),
        ["event-01", "event-02", "event-03", "event-04"]
    );
    assert_eq!(state.history_event_visible_range(), Some((1, 4, 6)));
    assert!(!state.history_event_has_previous());
    assert!(state.history_event_has_next());

    state.history_event_show_next();
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    assert_eq!(state.history_event_visible_range(), Some((5, 6, 6)));
    assert!(state.history_event_has_previous());
    assert!(!state.history_event_has_next());

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-06"));
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &["event-07", "event-08", "event-09", "event-10", "event-11"],
            None,
        ))
    });
    wait_for_poll(&mut state);
    assert_eq!(
        visible_event_ids(&state),
        ["event-05", "event-06", "event-07", "event-08"]
    );
    assert!(state.history_event_has_previous());
    assert!(state.history_event_has_next());

    state.history_event_show_next();
    assert_eq!(
        visible_event_ids(&state),
        ["event-09", "event-10", "event-11"]
    );
    assert!(!state.history_event_has_next());
    assert!(!state.history_event_can_load_next());
    state.history_event_show_previous();
    assert_eq!(
        visible_event_ids(&state),
        ["event-05", "event-06", "event-07", "event-08"]
    );
    state.history_event_show_previous();
    assert_eq!(
        visible_event_ids(&state),
        ["event-01", "event-02", "event-03", "event-04"]
    );
}

#[test]
fn history_event_empty_page_advances_cursor_without_fabricating_items() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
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
    // Exercise the explicit continuation path after the automatic limit.
    state.history_event_empty_pages = 4;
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
fn legal_empty_event_page_keeps_the_current_slice_and_allows_retrying_the_cursor() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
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
            &[
                "event-01", "event-02", "event-03", "event-04", "event-05", "event-06",
            ],
            Some("event-06"),
        ))
    });
    wait_for_poll(&mut state);
    state.history_event_show_next();
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-06"));
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &[],
            Some("event-08"),
        ))
    });
    state.history_event_empty_pages = 4;
    wait_for_poll(&mut state);
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    assert!(state.history_event_can_load_next());

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-08"));
        Err("temporary event failure".to_owned())
    });
    wait_for_poll(&mut state);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    assert!(state.history_event_can_load_next());

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-08"));
        Ok(event_response(
            "event",
            Some("canonical-event"),
            1_780_000_000_000,
            &["event-09", "event-10"],
            None,
        ))
    });
    wait_for_poll(&mut state);
    assert_eq!(
        visible_event_ids(&state),
        ["event-05", "event-06", "event-09", "event-10"]
    );
    assert!(!state.history_event_can_load_next());
}

#[test]
fn failed_event_page_keeps_loaded_rows_and_the_current_slice() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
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
            &[
                "event-01", "event-02", "event-03", "event-04", "event-05", "event-06",
            ],
            Some("event-06"),
        ))
    });
    wait_for_poll(&mut state);
    state.history_event_show_next();
    let previous_rows = state.history_event_items().to_vec();

    state.load_next_history_event_with(|_| Err("mock event service failed".to_owned()));
    wait_for_poll(&mut state);

    assert_eq!(state.history_event_items(), previous_rows);
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    assert!(state.history_event_can_load_next());
}

#[test]
fn event_identity_change_keeps_rows_and_requires_an_explicit_reload() {
    let (base_url, requests, server) = start_identity_change_fixture();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url.clone()),
        history_results_node: Some(super::test_node(&base_url)),
        history_results_base_url: Some(base_url),
        workspace: Workspace::History,
        ..State::default()
    };
    state
        .history_event_ids
        .insert("history-1".into(), "event".into());
    state.begin_history_event_refresh("history-1");
    let first_request = requests
        .recv_timeout(std::time::Duration::from_secs(1))
        .expect("first event request reaches local fixture");
    assert!(String::from_utf8_lossy(&first_request).contains("/api/v1/events/event"));
    wait_for_poll(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    state.history_event_show_next();
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);

    state.load_next_history_event();
    let changed_request = requests
        .recv_timeout(std::time::Duration::from_secs(1))
        .expect("next event request reaches local fixture");
    let changed_request = String::from_utf8_lossy(&changed_request);
    assert!(changed_request.contains("after=event-06"));
    wait_for_poll(&mut state);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert_eq!(state.history_event_items().len(), 6);
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    assert!(state.history_event_reload_required);
    assert!(!state.history_event_can_load_next());

    state.reload_history_event();
    let failed_reload_request = requests
        .recv_timeout(std::time::Duration::from_secs(1))
        .expect("failed explicit reload reaches local fixture");
    let failed_reload_request = String::from_utf8_lossy(&failed_reload_request);
    assert!(failed_reload_request.contains("/api/v1/events/event"));
    assert!(!failed_reload_request.contains("after="));
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    wait_for_poll(&mut state);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    assert!(state.history_event_reload_required);

    state.reload_history_event();
    let reload_request = requests
        .recv_timeout(std::time::Duration::from_secs(1))
        .expect("successful explicit retry reaches local fixture");
    let reload_request = String::from_utf8_lossy(&reload_request);
    assert!(reload_request.contains("/api/v1/events/event"));
    assert!(!reload_request.contains("after="));
    assert_eq!(visible_event_ids(&state), ["event-05", "event-06"]);
    wait_for_poll(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(visible_event_ids(&state), ["event-09"]);
    assert!(!state.history_event_reload_required);
    server.join().expect("event fixture thread completes");
}

#[test]
fn history_event_invalid_page_is_visible_as_an_error() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        history_results_base_url: Some("https://fixture.test".into()),
        history_results_node: Some(super::test_node("https://fixture.test")),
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
        history_results_node: Some(super::test_node("https://fixture.test")),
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
        history_results_node: Some(super::test_node("https://fixture.test")),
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
