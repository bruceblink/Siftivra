use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Mutex;
use std::thread::{self, JoinHandle};

use rune::{Key, KeyEvent, TextEdit, Tx};
use siftivra_core::feed::FeedItem;

use crate::feed::{
    ALL_SOURCES, FIXTURE_BATCH_JSON, FeedStatus, apply_fixture_result, load_fixture_items,
    safe_external_url, validate_remote_base_url,
};
use crate::load_remote_items;
use crate::state::State;
use crate::ui::{filtered_items, next_selected_item, on_key};

static BATCH_FIXTURE_LOCK: Mutex<()> = Mutex::new(());

fn start_batch_fixture() -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local batch fixture");
    let address = listener.local_addr().expect("batch fixture address");
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept batch request");
        let mut request = vec![0_u8; 8 * 1024];
        let request_len = stream.read(&mut request).expect("read batch request");
        request.truncate(request_len);

        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            FIXTURE_BATCH_JSON.len()
        );
        stream
            .write_all(response_headers.as_bytes())
            .expect("write batch response headers");
        stream
            .write_all(FIXTURE_BATCH_JSON)
            .expect("write batch response body");
        request
    });
    (format!("http://{address}"), worker)
}

#[test]
fn fixture_refresh_changes_state() {
    let mut state = State::default();
    assert!(!state.refreshed);
    state.refresh_fixture();
    assert!(state.refreshed);
}

#[test]
fn remote_loader_posts_batch_and_maps_feed_items() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("batch fixture lock");
    let (base_url, worker) = start_batch_fixture();

    let items = load_remote_items(&base_url).expect("local remote fixture should load");
    let request = String::from_utf8(worker.join().expect("batch fixture worker"))
        .expect("batch request is valid UTF-8");

    assert!(
        request.starts_with("POST /api/v1/sources/batch HTTP/1.1"),
        "unexpected request: {request}"
    );
    assert!(
        request.contains("hackernews"),
        "unexpected request body: {request}"
    );
    assert!(
        request.contains("limit"),
        "unexpected request body: {request}"
    );
    assert_eq!(items.len(), 4);
    assert_eq!(items[0].id, "fixture-rust-offline");
    assert_eq!(items[0].title, "How Rust makes offline apps reliable");
    assert!(items[0].source_ids.contains("hackernews"));
}

#[test]
fn remote_loader_rejects_invalid_base_url_before_network_io() {
    let error = load_remote_items("file:///tmp/news").expect_err("file URL must be rejected");

    assert!(
        error.contains("unsupported HTTP URL"),
        "unexpected error: {error}"
    );
}

#[test]
fn remote_base_url_validation_requires_explicit_http_url() {
    assert_eq!(
        validate_remote_base_url("https://news.example.test/"),
        Ok("https://news.example.test".to_owned())
    );
    for invalid in [
        "",
        " https://news.example.test",
        "file:///tmp/news",
        "https://news.example.test?token=secret",
        "https://news.example.test#fragment",
    ] {
        assert!(
            validate_remote_base_url(invalid).is_err(),
            "unexpectedly accepted {invalid:?}"
        );
    }
}

#[test]
fn remote_refresh_runs_off_ui_thread_and_replaces_feed_after_poll() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    state.begin_remote_refresh_with(|_| load_fixture_items());
    assert_eq!(state.status, FeedStatus::RemoteLoading);

    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(changed, "remote worker did not publish a result");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items.len(), 4);
    assert!(
        state
            .source_options
            .iter()
            .any(|source| source.id == "hackernews")
    );
}

#[test]
fn invalid_remote_opt_in_keeps_existing_feed_and_never_starts_worker() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous = state.feed_items.clone();
    state.remote_base_url = TextEdit::new("file:///tmp/news");

    state.begin_remote_refresh();

    assert_eq!(
        state.status,
        FeedStatus::RemoteError("remote base URL must be an absolute HTTP(S) URL".into())
    );
    assert_eq!(state.feed_items, previous);
    assert!(state.remote_result.is_none());
}

fn sample_item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Sample title",
        "https://example.test/sample",
        "2026-12-20T00:00:00Z",
        "sample-source",
    )
}

#[test]
fn successful_fixture_result_replaces_items_and_sets_refreshed_status() {
    let previous = vec![sample_item("old")];
    let current = vec![sample_item("new")];
    let (items, status) = apply_fixture_result(&previous, Ok(current.clone()));

    assert_eq!(items, current);
    assert_eq!(status, FeedStatus::Refreshed);
}

#[test]
fn invalid_fixture_result_retains_items_and_sets_error_status() {
    let previous = vec![sample_item("old")];
    let (items, status) = apply_fixture_result(&previous, Err("invalid response".into()));

    assert_eq!(items, previous);
    assert_eq!(status, FeedStatus::Error("invalid response".into()));
}

#[test]
fn selected_source_filters_fixture_items() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, "rust-blog", "");

    assert_eq!(items.len(), 4);
    assert_eq!(visible.len(), 2);
    assert!(
        visible
            .iter()
            .all(|item| item.source_ids.contains("rust-blog"))
    );
}

#[test]
fn title_filter_matches_case_insensitively() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, ALL_SOURCES, "RUST");

    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].id, "fixture-rust-offline");
}

#[test]
fn source_and_title_filters_keep_empty_results_visible() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, "rust-blog", "no matching title");

    assert!(visible.is_empty());
    assert_eq!(visible.len(), 0);
}

#[test]
fn keyboard_selection_moves_through_visible_items_and_clamps() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, ALL_SOURCES, "");

    assert_eq!(
        next_selected_item(&visible, None, true).as_deref(),
        Some(visible[0].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[0].id.as_str()), true).as_deref(),
        Some(visible[1].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[0].id.as_str()), false).as_deref(),
        Some(visible[0].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[3].id.as_str()), true).as_deref(),
        Some(visible[3].id.as_str())
    );
}

#[test]
fn keyboard_handler_updates_selection_and_clears_with_escape() {
    let mut state = State::default();
    state.refresh_fixture();
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("fixture-rust-offline"));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("fixture-cargo-lock"));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));
    assert!(state.selected_item.is_none());
}

#[test]
fn enter_requests_the_selected_safe_external_url() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("fixture-rust-offline".to_owned());
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Enter), &mut tx));
    let requests = tx.take_cold(|cold| &mut cold.open_urls);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url,
        "https://example.test/articles/rust-offline"
    );
}

#[test]
fn safe_external_url_accepts_http_and_https_only() {
    assert_eq!(
        safe_external_url("https://example.test/articles/rust"),
        Some("https://example.test/articles/rust")
    );
    assert_eq!(
        safe_external_url("HTTP://example.test/articles/rust"),
        Some("HTTP://example.test/articles/rust")
    );
    for invalid in [
        "javascript:alert(1)",
        "file:///tmp/article",
        "https:///missing-host",
        "https://user@example.test/article",
        "https://example.test:bad/article",
        "https://example.test:/article",
        " https://example.test/article",
        "https://example.test/article\nnext",
    ] {
        assert_eq!(
            safe_external_url(invalid),
            None,
            "unexpectedly accepted {invalid:?}"
        );
    }
}

#[test]
fn refresh_preserves_source_and_title_filter_state() {
    let mut state = State {
        selected_source: "rust-blog".to_owned(),
        filter_text: TextEdit::new("GUI"),
        ..State::default()
    };

    state.refresh_fixture();

    assert_eq!(state.selected_source, "rust-blog");
    assert_eq!(state.filter_text.text, "GUI");
    assert_eq!(
        filtered_items(
            &state.feed_items,
            &state.selected_source,
            &state.filter_text.text,
        )
        .len(),
        1
    );
}
