use std::io::Write;
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use serde_json::{Value, json};

use super::{HISTORY_SEARCH_JSON, read_http_request};
use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

fn response(empty: bool) -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(HISTORY_SEARCH_JSON).unwrap();
    body["meta"]["sourceId"] = json!("history-source");
    body["meta"]["since"] = json!(1_735_689_600_000_u64);
    body["meta"]["limit"] = json!(7);
    body["data"]["items"][0]["publishedAt"] = json!(1_780_000_000_000_u64);
    if empty {
        body["data"]["items"] = json!([]);
        body["meta"]["itemCount"] = json!(0);
    }
    serde_json::to_vec(&body).unwrap()
}

fn edit(runtime: &mut Runtime<State>, key: &str, value: &str) {
    runtime.frame(0.0);
    runtime.click(key);
    runtime.key(KeyEvent {
        key: Key::Command('a'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    });
    runtime.paste(value);
    runtime.frame(0.0);
}

fn wait_for_result(runtime: &mut Runtime<State>) {
    for _ in 0..300 {
        if runtime.state.poll_remote() {
            return;
        }
        thread::sleep(Duration::from_millis(10));
    }
    panic!("History request did not settle");
}

#[test]
fn compact_history_fields_stack_and_keep_keyboard_focus() {
    for size in [(1200.0, 820.0), (960.0, 640.0)] {
        let state = State {
            workspace: Workspace::History,
            ..State::default()
        };
        let mut runtime = Runtime::new(state, crate::ui::view, size, Env::new(true, 1.0));
        runtime.frame(0.0);
        let source = runtime.find("history-source").unwrap();
        let since = runtime.find("history-since").unwrap();
        let limit = runtime.find("history-limit").unwrap();
        assert!(source.1 < since.1 && since.1 < limit.1, "{size:?}");
        edit(&mut runtime, "history-source", "history-source");
        assert!(runtime.state.history_filters.source.focused);
        assert_eq!(runtime.state.history_filters.source.text, "history-source");
        edit(&mut runtime, "history-since", "2025-01-01");
        assert!(runtime.state.history_filters.since.focused);
        assert_eq!(runtime.state.history_filters.since.text, "2025-01-01");
        assert!(!runtime.state.has_remote_work());
    }
}

#[test]
fn history_form_sends_complete_request_only_on_search_and_replaces_with_empty() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    listener.set_nonblocking(true).unwrap();
    let state = State {
        workspace: Workspace::History,
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    edit(&mut runtime, "history-source", "history-source");
    edit(&mut runtime, "history-since", "2025-01-01");
    edit(&mut runtime, "history-limit", "7");
    assert_eq!(runtime.state.history_filters.source.text, "history-source");
    assert_eq!(runtime.state.history_filters.since.text, "2025-01-01");
    assert_eq!(runtime.state.history_filters.limit.text, "7");
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    listener.set_nonblocking(false).unwrap();
    let server = thread::spawn(move || {
        let mut requests = Vec::new();
        for empty in [false, true] {
            let (mut stream, _) = crate::remote_transport_tests::accept_business(&listener);
            requests.push(read_http_request(&mut stream));
            let body = response(empty);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(&body).unwrap();
        }
        requests
    });
    runtime.click("history-search");
    wait_for_result(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(runtime.state.feed_items.len(), 1);
    runtime.frame(0.0);
    runtime.click("history-search");
    wait_for_result(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::HistoryRefreshed);
    assert!(runtime.state.feed_items.is_empty());
    let requests = server.join().unwrap();
    for request in requests {
        let request = String::from_utf8(request).unwrap();
        assert!(request.starts_with("GET /api/v1/articles/search?q=rust&limit=7&source=history-source&since=1735689600000 "), "{request}");
    }
}

#[test]
fn invalid_filters_preserve_results_without_starting_a_request() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut state = State {
        workspace: Workspace::History,
        remote_base_url: TextEdit::new(format!("http://{}", listener.local_addr().unwrap())),
        ..State::default()
    };
    state.apply_history_result(
        state.remote_base_url.text.clone(),
        "rust".into(),
        Ok(crate::feed::HistorySearchResult::session_only(vec![
            super::history_item("old"),
        ])),
    );
    let previous = state.feed_items.clone();
    for (source, since, limit) in [
        ("bad source", "", "20"),
        ("", "not-a-date", "20"),
        ("", "", "0"),
        ("", "", "101"),
        ("", "", "x"),
    ] {
        state.history_filters.source.text = source.into();
        state.history_filters.since.text = since.into();
        state.history_filters.limit.text = limit.into();
        state.begin_history_refresh("rust");
        assert!(matches!(state.status, FeedStatus::HistoryError(_)));
        assert_eq!(state.feed_items, previous);
        assert!(!state.has_remote_work());
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn changed_filters_and_endpoint_reject_inflight_and_cached_results() {
    for change_endpoint in [false, true] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let (ready_tx, ready_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let server = thread::spawn(move || {
            let (mut stream, _) = crate::remote_transport_tests::accept_business(&listener);
            let request = read_http_request(&mut stream);
            ready_tx.send(()).unwrap();
            release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            let body = response(false);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(&body).unwrap();
            request
        });
        let mut state = State {
            workspace: Workspace::History,
            remote_base_url: TextEdit::new(url.clone()),
            ..State::default()
        };
        state.history_filters.source.text = "history-source".into();
        state.history_filters.since.text = "2025-01-01".into();
        state.history_filters.limit.text = "7".into();
        state.begin_history_refresh("rust");
        // A cache scope is not eligible until node discovery and the search settle.
        assert!(state.history_cache_attempt.is_none());
        let ticket = state.remote_ticket.expect("active search ticket");
        let request = state.history_request_from_inputs("rust", &url).unwrap();
        ready_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        if change_endpoint {
            state.remote_base_url.text = "http://127.0.0.1:1".into();
        } else {
            state.history_filters.limit.text = "8".into();
        }
        let cached = crate::feed::history_result_from_payload(&request, &response(false)).unwrap();
        assert!(!state.apply_cached_history_snapshot(
            ticket,
            url.clone(),
            request,
            1_800_000_000_000,
            cached,
            1_800_000_000_001
        ));
        release_tx.send(()).unwrap();
        for _ in 0..300 {
            if state.poll_remote() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        assert!(matches!(state.status, FeedStatus::HistoryError(_)));
        assert!(state.feed_items.is_empty());
        server.join().unwrap();
    }
}
