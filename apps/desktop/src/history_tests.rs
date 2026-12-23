use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;

use rune::TextEdit;
use serde_json::json;
use siftivra_contract::ArticleEventResponse;
use siftivra_core::feed::FeedItem;

use crate::feed::{FeedStatus, history_request, history_result_from_payload, load_remote_history};
use crate::history_state::history_fixture_scene;
use crate::state::{State, Workspace, history_scene_with_inputs};

const HISTORY_SEARCH_JSON: &[u8] = br#"{
    "data": {
        "status": "ok",
        "searchMode": "fts",
        "query": "rust",
        "items": [{
            "articleKey": "history-1",
            "canonicalUrl": "https://example.test/history-1",
            "title": "History article",
            "eventId": "event-1",
            "sourceIds": ["history-source"],
            "item": {
                "id": "history-item",
                "title": "History article",
                "url": "https://example.test/history-1"
            }
        }]
    },
    "meta": {
        "generatedAt": 1780000000000,
        "itemCount": 1,
        "sourceId": null,
        "since": null,
        "limit": 20
    },
    "errors": []
}"#;

fn start_history_fixture() -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind history fixture");
    let address = listener.local_addr().expect("history fixture address");
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept history request");
        let request = read_http_request(&mut stream);
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            HISTORY_SEARCH_JSON.len()
        );
        stream
            .write_all(headers.as_bytes())
            .expect("write history response headers");
        stream
            .write_all(HISTORY_SEARCH_JSON)
            .expect("write history response body");
        request
    });
    (format!("http://{address}"), worker)
}

fn read_http_request(stream: &mut TcpStream) -> Vec<u8> {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("set history request timeout");
    let mut request = Vec::new();
    let mut chunk = [0_u8; 4 * 1024];
    while request.len() < 16 * 1024 {
        let remaining = (16 * 1024 - request.len()).min(chunk.len());
        let count = stream
            .read(&mut chunk[..remaining])
            .expect("read history request");
        if count == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..count]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    request
}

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

fn wait_for_poll(state: &mut State) {
    for _ in 0..100 {
        if state.poll_remote() {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("history worker did not publish a result");
}

#[test]
fn default_state_has_no_history_task() {
    let state = State::default();

    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
}

#[test]
fn history_fixture_scene_sets_history_and_event_state() {
    let mut state = State::default();

    history_fixture_scene(&mut state);

    assert_eq!(state.workspace, Workspace::History);
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(state.feed_items.len(), 1);
    assert_eq!(state.feed_items[0].id, "history-fixture-article");
    assert_eq!(
        state.selected_item.as_deref(),
        Some("history-fixture-article")
    );
    assert_eq!(state.source_options.len(), 1);
    assert_eq!(state.source_options[0].id, "history-fixture-source");
    assert_eq!(
        state.history_event_ids.get("history-fixture-article"),
        Some(&"history-fixture-event".to_owned())
    );
    assert_eq!(
        state.history_event_id.as_deref(),
        Some("history-fixture-event")
    );
    assert_eq!(state.history_event_items.len(), 1);
    assert_eq!(
        state.history_event_items[0].id,
        "history-fixture-event-item"
    );
    assert!(!state.history_event_can_load_next());
}

#[test]
fn history_article_without_event_id_has_no_load_target() {
    let state = State {
        workspace: Workspace::History,
        feed_items: vec![history_item("history-without-event")],
        selected_item: Some("history-without-event".to_owned()),
        ..State::default()
    };

    assert!(
        state
            .history_event_id_for_article("history-without-event")
            .is_none()
    );
}

#[test]
fn history_scene_requires_explicit_base_and_nonempty_query() {
    let mut state = State::default();

    assert!(!history_scene_with_inputs(&mut state, None, None));
    assert_eq!(state.workspace, Workspace::History);
    assert!(state.remote_result.is_none());
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));

    assert!(!history_scene_with_inputs(
        &mut state,
        Some("https://fixture.test".into()),
        Some("  ".into()),
    ));
    assert!(state.remote_result.is_none());
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));
}

#[test]
fn history_workspace_rejects_missing_base_or_empty_query_without_starting_io() {
    let mut state = State::default();
    state.set_workspace(Workspace::History);
    state.remote_base_url = TextEdit::new("");
    state.begin_history_refresh_with("rust", |_, _| panic!("invalid base must not start IO"));
    assert!(state.remote_result.is_none());
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));

    state.remote_base_url = TextEdit::new("https://fixture.test");
    state.begin_history_refresh_with("  ", |_, _| panic!("empty query must not start IO"));
    assert!(state.remote_result.is_none());
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));
}

#[test]
fn history_workspace_search_updates_results_and_query_state() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.set_workspace(Workspace::History);
    state.begin_history_refresh_with(" rust ", |base_url, query| {
        assert_eq!(base_url, "https://fixture.test");
        assert_eq!(query, "rust");
        Ok(vec![history_item("history-workspace")])
    });
    assert_eq!(state.status, FeedStatus::HistoryLoading);

    wait_for_poll(&mut state);

    assert_eq!(state.workspace, Workspace::History);
    assert_eq!(state.history_query.text, "rust");
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(state.feed_items, [history_item("history-workspace")]);
}

#[test]
fn switching_workspace_cancels_pending_history_result() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.set_workspace(Workspace::History);
    state.begin_history_refresh_with("rust", |_, _| {
        thread::sleep(Duration::from_millis(20));
        Ok(vec![history_item("history-cancelled")])
    });
    assert!(state.remote_result.is_some());

    state.set_workspace(Workspace::Feed);

    assert_eq!(state.workspace, Workspace::Feed);
    assert!(state.remote_result.is_none());
}

#[test]
fn history_success_updates_status_and_feed_items() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    state.begin_history_refresh_with("rust", |base_url, query| {
        assert_eq!(base_url, "https://fixture.test");
        assert_eq!(query, "rust");
        Ok(vec![history_item("history-1")])
    });
    assert_eq!(state.status, FeedStatus::HistoryLoading);

    wait_for_poll(&mut state);

    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(state.feed_items, [history_item("history-1")]);
    assert_eq!(state.selected_source, "all");
}

#[test]
fn history_loader_maps_validated_rows_to_feed_items() {
    let (base_url, worker) = start_history_fixture();

    let items = load_remote_history(&base_url, "rust").expect("history fixture is valid");
    let request = String::from_utf8(worker.join().expect("history fixture worker"))
        .expect("history request is valid UTF-8");

    assert!(request.starts_with("GET /api/v1/articles/search?q=rust&limit=20 HTTP/1.1\r\n"));
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, "history-1");
    assert_eq!(items[0].title, "History article");
    assert_eq!(items[0].url, "https://example.test/history-1");
    assert_eq!(items[0].published_at, "unknown");
    assert!(items[0].source_ids.contains("history-source"));
}

#[test]
fn history_search_preserves_registered_event_ids() {
    let result = history_result_from_payload(&history_request("rust"), HISTORY_SEARCH_JSON)
        .expect("history fixture should decode");

    assert_eq!(
        result.event_ids.get("history-1"),
        Some(&"event-1".to_owned())
    );
}

#[test]
fn scene_started_worker_wakes_after_setup_installs_waker() {
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let wake_count = Arc::new(AtomicUsize::new(0));
    let wake_count_for_waker = Arc::clone(&wake_count);
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    state.begin_history_refresh_with("rust", move |_, _| {
        started_tx.send(()).expect("history worker started");
        release_rx.recv().expect("history worker release signal");
        done_tx.send(()).expect("history worker completed");
        Ok(vec![history_item("history-setup")])
    });
    started_rx.recv().expect("history worker started");

    state.set_waker(Arc::new(move || {
        wake_count_for_waker.fetch_add(1, Ordering::SeqCst);
    }));
    assert_eq!(wake_count.load(Ordering::SeqCst), 1);

    release_tx.send(()).expect("release history worker");
    done_rx.recv().expect("history worker completed");
    for _ in 0..100 {
        if wake_count.load(Ordering::SeqCst) >= 2 {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(wake_count.load(Ordering::SeqCst) >= 2);
    assert!(state.poll_remote());
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
}

#[test]
fn late_history_result_cannot_replace_newer_result() {
    let (old_started_tx, old_started_rx) = mpsc::channel();
    let (old_release_tx, old_release_rx) = mpsc::channel();
    let (old_done_tx, old_done_rx) = mpsc::channel();
    let (new_done_tx, new_done_rx) = mpsc::channel();
    let old_item = history_item("old-history");
    let new_item = history_item("new-history");
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    let old_item_for_loader = old_item.clone();
    state.begin_history_refresh_with("old", move |_, _| {
        old_started_tx.send(()).expect("old history worker started");
        old_release_rx
            .recv()
            .expect("old history worker release signal");
        old_done_tx.send(()).expect("old history worker completed");
        Ok(vec![old_item_for_loader])
    });
    old_started_rx.recv().expect("old history worker started");

    let new_item_for_loader = new_item.clone();
    state.begin_history_refresh_with("new", move |_, _| {
        new_done_tx.send(()).expect("new history worker completed");
        Ok(vec![new_item_for_loader])
    });
    new_done_rx.recv().expect("new history worker completed");
    wait_for_poll(&mut state);
    assert_eq!(state.feed_items, [new_item]);

    old_release_tx.send(()).expect("release old history worker");
    old_done_rx.recv().expect("old history worker completed");
    for _ in 0..20 {
        assert!(!state.poll_remote());
        thread::yield_now();
    }
    assert_eq!(state.feed_items, [history_item("new-history")]);
}

#[test]
fn history_event_detail_loads_a_validated_first_page() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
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
