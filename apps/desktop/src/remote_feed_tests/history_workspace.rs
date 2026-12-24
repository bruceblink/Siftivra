use std::thread;
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use super::{fixture_lock, start_batch_fixture};
use crate::feed::{FIXTURE_BATCH_JSON, FeedStatus, SourceOption};
use crate::state::{State, Workspace};

#[test]
fn connect_from_history_uses_the_restored_feed_source_in_the_request() {
    let _fixture_lock = fixture_lock();
    let mut response: serde_json::Value =
        serde_json::from_slice(FIXTURE_BATCH_JSON).expect("batch fixture JSON");
    let sources = response["data"]
        .as_array()
        .expect("fixture source array")
        .iter()
        .filter(|source| source["id"] == "rust-blog")
        .cloned()
        .collect::<Vec<_>>();
    response["data"] = serde_json::Value::Array(sources);
    response["meta"]["requestedSourceCount"] = serde_json::json!(1);
    response["meta"]["resolvedSourceCount"] = serde_json::json!(1);
    response["meta"]["itemCount"] = serde_json::json!(2);
    response["meta"]["unfilteredItemCount"] = serde_json::json!(2);
    response["meta"]["filters"]["sourceIds"] = serde_json::json!(["rust-blog"]);
    let (base_url, worker) =
        start_batch_fixture(serde_json::to_vec(&response).expect("single-source batch response"));
    let previous_item = FeedItem::new(
        "previous-rust-blog-article",
        "Previous Rust Blog article",
        "https://example.test/previous-rust-blog-article",
        "2026-12-20T03:00:00Z",
        "rust-blog",
    );
    let mut state = State {
        remote_base_url: TextEdit::new(base_url.clone()),
        feed_items: vec![previous_item.clone()],
        source_options: vec![SourceOption {
            id: "rust-blog".to_owned(),
            name: "Rust Blog".to_owned(),
        }],
        selected_source: "rust-blog".to_owned(),
        status: FeedStatus::RemoteRefreshed,
        ..State::default()
    };
    let node = siftivra_api::RemoteNodeIdentity::new(&base_url, "test-node").unwrap();
    state.remote_feed_endpoint = Some(base_url.clone());
    state.remote_feed_node = Some(node.clone());
    state.remote_source_directory_node = Some(node);
    state.remote_source_directory = Some((base_url.clone(), state.source_options.clone()));
    state.set_workspace(Workspace::History);
    state.apply_history_result(
        base_url,
        "rust".to_owned(),
        Ok(crate::feed::HistorySearchResult::session_only(vec![
            FeedItem::new(
                "history-article",
                "History article",
                "https://example.test/history-article",
                "2026-12-20T03:00:00Z",
                "history-source",
            ),
        ])),
    );
    state.selected_source = "history-source".to_owned();

    state.begin_remote_refresh();
    assert_eq!(state.workspace, Workspace::Feed);
    assert_eq!(state.feed_items, [previous_item]);
    assert_eq!(state.selected_source, "rust-blog");
    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(
        changed,
        "the Feed request did not publish its local response"
    );

    let request_body = worker.join().expect("batch fixture worker");
    let request: serde_json::Value =
        serde_json::from_slice(&request_body).expect("batch request JSON");
    assert_eq!(request["sources"], serde_json::json!(["rust-blog"]));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(
        state
            .feed_items
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["fixture-filter-composition", "fixture-gui-reading"]
    );
}
