use std::thread;
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;
use siftivra_core::virtual_feed::{RowKey, ScrollAnchor};

use crate::feed::{FIXTURE_REMOTE_BATCH_JSON, FeedStatus, SourceOption};
use crate::state::State;

use super::{fixture_lock, old_item, start_batch_fixture};

fn source_status_body(
    status: &str,
    partial: bool,
    error_message: Option<&str>,
    empty: bool,
) -> Vec<u8> {
    let mut body: serde_json::Value =
        serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).expect("remote batch fixture JSON");
    body["data"][0]["status"] = serde_json::json!(status);
    body["meta"]["partial"] = serde_json::Value::Bool(partial);
    if empty {
        body["data"][0]["items"] = serde_json::json!([]);
        body["meta"]["itemCount"] = serde_json::json!(0);
        body["meta"]["unfilteredItemCount"] = serde_json::json!(0);
    }
    body["errors"] = error_message
        .map(|message| {
            serde_json::json!([{
                "code": "SOURCE_ERROR",
                "sourceId": "hackernews",
                "message": message,
            }])
        })
        .unwrap_or_else(|| serde_json::json!([]));
    serde_json::to_vec(&body).expect("remote batch fixture serialization")
}

fn poll_remote_until_ready(state: &mut State) -> bool {
    for _ in 0..100 {
        if state.poll_remote() {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn existing_remote_article() -> FeedItem {
    FeedItem::new(
        "fixture-rust-offline",
        "How Rust makes offline apps reliable",
        "https://example.test/articles/rust-offline",
        "2026-12-20T02:45:00Z",
        "hackernews",
    )
}

#[test]
fn stale_cache_and_degraded_cache_with_items_are_displayed_as_stale() {
    for wire_status in ["stale-cache", "degraded-cache"] {
        let _fixture_lock = fixture_lock();
        let (base_url, worker) =
            start_batch_fixture(source_status_body(wire_status, false, None, false));
        let mut state = State {
            remote_base_url: TextEdit::new(base_url),
            ..State::default()
        };
        state.begin_remote_refresh_with(|_| Ok(vec![existing_remote_article()]));
        assert!(poll_remote_until_ready(&mut state));
        let endpoint = state.remote_base_url.text.clone();
        let node = siftivra_api::RemoteNodeIdentity::new(&endpoint, "test-node").unwrap();
        state.remote_feed_node = Some(node.clone());
        state.remote_source_directory_node = Some(node.clone());
        state.use_reading_scope(crate::state::node_reading_scope(&node));
        state.selected_source = "hackernews".to_owned();
        state.selected_item = Some("fixture-rust-offline".to_owned());
        state.source_options = vec![SourceOption {
            id: "hackernews".to_owned(),
            name: "Hacker News".to_owned(),
        }];
        state.remote_source_directory = Some((endpoint, state.source_options.clone()));
        state.feed_scroll_anchor = Some(ScrollAnchor::new(RowKey::new(0), 12.0));
        state.feed_scroll_anchor_id = Some("fixture-rust-offline".to_owned());
        assert!(state.set_reading_status("fixture-rust-offline", ReadingStatus::Saved));

        state.begin_remote_refresh();
        let changed = poll_remote_until_ready(&mut state);
        worker.join().expect("batch fixture worker");

        assert!(
            changed,
            "{wire_status} response did not reach desktop state"
        );
        assert_eq!(state.status, FeedStatus::Stale, "wire status {wire_status}");
        assert_eq!(state.status.label(), "Stale cache · refresh recommended");
        assert!(
            state
                .feed_items
                .iter()
                .any(|item| item.id == "fixture-rust-offline")
        );
        assert_eq!(state.selected_source, "hackernews");
        assert_eq!(state.selected_item.as_deref(), Some("fixture-rust-offline"));
        assert_eq!(
            state.feed_scroll_anchor_id.as_deref(),
            Some("fixture-rust-offline")
        );
        assert_eq!(
            state.reading_status("fixture-rust-offline"),
            ReadingStatus::Saved
        );
    }
}

#[test]
fn partial_and_error_responses_override_stale_status_and_keep_old_feed() {
    for (partial, error_message) in [
        (true, Some("source unavailable")),
        (false, Some("source unavailable")),
    ] {
        let _fixture_lock = fixture_lock();
        let (base_url, worker) = start_batch_fixture(source_status_body(
            "stale-cache",
            partial,
            error_message,
            false,
        ));
        let previous_item = old_item();
        let mut state = State {
            remote_base_url: TextEdit::new(base_url),
            feed_items: vec![previous_item.clone()],
            ..State::default()
        };

        state.begin_remote_refresh();
        let changed = poll_remote_until_ready(&mut state);
        worker.join().expect("batch fixture worker");

        assert!(
            changed,
            "stale diagnostic response did not reach desktop state"
        );
        assert_eq!(state.feed_items, vec![previous_item]);
        if partial {
            assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
        } else {
            assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        }
    }
}

#[test]
fn successful_cache_statuses_and_empty_result_keep_existing_semantics() {
    for (wire_status, empty) in [
        ("cache", false),
        ("success", false),
        ("empty", true),
        ("stale-cache", true),
    ] {
        let _fixture_lock = fixture_lock();
        let (base_url, worker) =
            start_batch_fixture(source_status_body(wire_status, false, None, empty));
        let mut state = State {
            remote_base_url: TextEdit::new(base_url),
            feed_items: vec![old_item()],
            ..State::default()
        };

        state.begin_remote_refresh();
        let changed = poll_remote_until_ready(&mut state);
        worker.join().expect("batch fixture worker");

        assert!(
            changed,
            "{wire_status} response did not reach desktop state"
        );
        assert_eq!(
            state.status,
            FeedStatus::RemoteRefreshed,
            "wire status {wire_status}"
        );
        assert_eq!(
            state.feed_items.is_empty(),
            empty,
            "wire status {wire_status}"
        );
    }
}

#[test]
fn legacy_feed_api_returns_items_from_stale_cache_responses() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) =
        start_batch_fixture(source_status_body("stale-cache", false, None, false));

    let items = crate::load_remote_items(&base_url).expect("stale validated items remain usable");
    worker.join().expect("batch fixture worker");

    assert!(items.iter().any(|item| item.id == "fixture-rust-offline"));
}
