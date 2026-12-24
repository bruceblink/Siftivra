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
use siftivra_core::feed::FeedItem;

use crate::feed::{FeedStatus, history_request, history_result_from_payload, load_remote_history};
use crate::history_state::history_fixture_scene;
use crate::state::{State, Workspace, history_scene_with_inputs};

pub(crate) fn test_node(endpoint: &str) -> siftivra_api::RemoteNodeIdentity {
    siftivra_api::RemoteNodeIdentity::new(endpoint, "test-node").unwrap()
}

fn write_event_response(
    stream: &mut TcpStream,
    response: &siftivra_contract::ArticleEventResponse,
) {
    let mut value = serde_json::to_value(response).expect("event response serializes");
    remove_null_fields(&mut value);
    let body =
        serde_json::to_vec(&value).expect("event response serializes without null option fields");
    let headers = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream
        .write_all(headers.as_bytes())
        .expect("write event response headers");
    stream.write_all(&body).expect("write event response body");
}

fn remove_null_fields(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(fields) => {
            fields.retain(|_, value| !value.is_null());
            for value in fields.values_mut() {
                remove_null_fields(value);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                remove_null_fields(item);
            }
        }
        _ => {}
    }
}

#[path = "history_tests/cache_fallback.rs"]
mod cache_fallback;
#[path = "history_tests/event_cancel.rs"]
mod event_cancel;
#[path = "history_tests/event_projection.rs"]
mod event_projection;
#[path = "history_tests/event_tests.rs"]
mod event_tests;
#[path = "history_tests/search_filters.rs"]
mod search_filters;
#[path = "history_tests/search_mode.rs"]
mod search_mode;
#[path = "history_tests/search_page_limit.rs"]
mod search_page_limit;
#[path = "history_tests/source_attribution.rs"]
mod source_attribution;
#[path = "history_tests/workspace_view.rs"]
mod workspace_view;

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
    start_history_fixture_with_response(HISTORY_SEARCH_JSON.to_vec())
}

fn start_history_fixture_with_response(body: Vec<u8>) -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind history fixture");
    let address = listener.local_addr().expect("history fixture address");
    let worker = thread::spawn(move || {
        let (mut stream, _) = crate::remote_transport_tests::accept_business(&listener);
        let request = read_http_request(&mut stream);
        let headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(headers.as_bytes())
            .expect("write history response headers");
        stream
            .write_all(&body)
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
        workspace: Workspace::History,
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
fn mixed_history_search_keeps_valid_rows_and_does_not_persist_partial_response() {
    let mut body: serde_json::Value =
        serde_json::from_slice(HISTORY_SEARCH_JSON).expect("history fixture JSON parses");
    let mut invalid = body["data"]["items"][0].clone();
    invalid["canonicalUrl"] = serde_json::json!("javascript:alert(1)");
    let valid = body["data"]["items"][0].clone();
    body["data"]["items"] = serde_json::json!([invalid, valid]);
    body["meta"]["itemCount"] = serde_json::json!(2);
    let (base_url, worker) = start_history_fixture_with_response(
        serde_json::to_vec(&body).expect("mixed fixture serializes"),
    );

    let result = crate::feed::load_remote_history_snapshot(&base_url, "rust")
        .expect("valid envelope projects its valid article");
    let request = String::from_utf8(worker.join().expect("fixture worker finishes"))
        .expect("History request is valid HTTP text");

    assert!(request.starts_with("GET /api/v1/articles/search?q=rust&limit=20 HTTP/1.1\r\n"));
    assert_eq!(result.items.len(), 1);
    assert_eq!(result.items[0].id, "history-1");
    assert_eq!(result.dropped_rows, 1);
    assert!(result.snapshot.is_none());

    let mut state = State {
        workspace: Workspace::History,
        remote_base_url: TextEdit::new(base_url.clone()),
        ..State::default()
    };
    state.apply_history_result(base_url, "rust".to_owned(), Ok(result));
    assert_eq!(state.status, FeedStatus::HistoryPartial { dropped_rows: 1 });
    assert_eq!(state.feed_items.len(), 1);
}

#[test]
fn unavailable_history_search_is_an_error_for_remote_and_saved_responses() {
    let mut body: serde_json::Value =
        serde_json::from_slice(HISTORY_SEARCH_JSON).expect("history fixture JSON parses");
    body["data"]["status"] = serde_json::json!("unavailable");
    body["data"]["searchMode"] = serde_json::json!("unavailable");
    body["data"]["items"] = serde_json::json!([]);
    body["meta"]["itemCount"] = serde_json::json!(0);
    let payload = serde_json::to_vec(&body).expect("unavailable response serializes");
    let (base_url, worker) = start_history_fixture_with_response(payload.clone());

    assert_eq!(
        crate::feed::load_remote_history_snapshot(&base_url, "rust")
            .err()
            .expect("unavailable is not a successful empty search"),
        "history index is unavailable (search mode: unavailable)"
    );
    worker.join().expect("fixture worker finishes");
    assert_eq!(
        history_result_from_payload(&history_request("rust"), &payload)
            .err()
            .expect("persisted unavailable result is not usable cache"),
        "persisted history index is unavailable"
    );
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
        workspace: Workspace::History,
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
        workspace: Workspace::History,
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
