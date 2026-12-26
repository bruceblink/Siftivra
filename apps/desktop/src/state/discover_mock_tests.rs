use rune::{Env, Runtime};
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use super::{FeedStatus, FeedTimeRange, SourceCatalog, State, Workspace, node_reading_scope};
use crate::feed::{ALL_SOURCES, SourceOption};

fn remote_view() -> State {
    let node = RemoteNodeIdentity::new("http://127.0.0.1:1", "original-node").unwrap();
    let source = SourceOption {
        id: "original-source".into(),
        name: "Original source".into(),
    };
    State {
        feed_items: vec![FeedItem::new(
            "original-article",
            "Original article",
            "https://example.test/original",
            "2026-12-20T00:00:00Z",
            "original-source",
        )],
        source_options: vec![source.clone()],
        selected_source: source.id.clone(),
        selected_item: Some("original-article".into()),
        status: FeedStatus::RemoteRefreshed,
        refreshed: true,
        remote_feed_endpoint: Some(node.endpoint().into()),
        remote_feed_node: Some(node.clone()),
        remote_source_directory: Some((node.endpoint().into(), vec![source])),
        remote_source_directory_node: Some(node.clone()),
        remote_source_catalog: Some((
            node.clone(),
            SourceCatalog {
                sources: vec![],
                columns: vec![],
            },
        )),
        reading_scope: node_reading_scope(&node),
        displayed_feed_time_range: Some(FeedTimeRange::Day),
        ..State::default()
    }
}

#[test]
fn discover_mock_entry_restores_remote_context_on_return() {
    let mut state = remote_view();
    let items = state.feed_items.clone();
    let node = state.remote_feed_node.clone();
    let scope = state.reading_scope.clone();
    state.discover_fixture();
    assert!(state.crawler_worker.is_none());
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("discover-load-mock");
    runtime.frame(0.0);
    assert!(runtime.state.crawler_fixture.is_some());
    assert!(runtime.state.feed_items.is_empty());
    assert!(
        runtime
            .state
            .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
            .unwrap()
    );
    assert_eq!(runtime.state.workspace, Workspace::Discover);
    assert_eq!(runtime.state.selected_source, ALL_SOURCES);
    // The mixed batch reserves one request for discovery and four for other sources.
    assert_eq!(runtime.state.feed_items.len(), 5);
    assert!(!runtime.state.has_remote_work());
    runtime.state.set_workspace(Workspace::Feed);
    assert_eq!(runtime.state.feed_items, items);
    assert_eq!(runtime.state.remote_feed_node, node);
    assert_eq!(runtime.state.reading_scope, scope);
    assert_eq!(runtime.state.selected_source, "original-source");
    assert_eq!(
        runtime.state.selected_item.as_deref(),
        Some("original-article")
    );
    assert_eq!(
        runtime.state.displayed_feed_time_range,
        Some(FeedTimeRange::Day)
    );
    assert!(runtime.state.remote_source_directory.is_some());
    assert!(runtime.state.remote_source_catalog.is_some());
    assert!(runtime.state.crawler_fixture.is_none());
    runtime.state.prepare_crawler_quit();
}

#[test]
fn local_feed_and_reading_state_survive_mock_preview() {
    let mut state = State::default();
    state.refresh_fixture();
    let items = state.feed_items.clone();
    let original_scope = state.reading_scope.clone();
    let original_id = items[0].id.clone();
    state.set_reading_status(&original_id, ReadingStatus::Saved);
    state.selected_item = Some(original_id.clone());
    state.discover_fixture();
    state.load_discover_mock();
    assert!(
        state
            .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
            .unwrap()
    );
    assert_ne!(state.reading_scope, original_scope);
    let mock_id = state.feed_items[0].id.clone();
    state.set_reading_status(&mock_id, ReadingStatus::Saved);
    assert_eq!(state.reading_status(&mock_id), ReadingStatus::Saved);
    state.set_reading_status(&mock_id, ReadingStatus::Hidden);
    assert_eq!(state.reading_status(&mock_id), ReadingStatus::Hidden);
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, items);
    assert_eq!(state.reading_scope, original_scope);
    assert_eq!(state.selected_item.as_deref(), Some(original_id.as_str()));
    assert_eq!(state.reading_status(&original_id), ReadingStatus::Saved);
    assert_eq!(state.reading_status(&mock_id), ReadingStatus::Unread);
    state.prepare_crawler_quit();
}

#[test]
fn discover_mock_refreshes_selected_source_through_worker() {
    let mut state = State::default();
    state.discover_fixture();
    assert!(state.crawler_worker.is_none());
    state.load_discover_mock();
    assert!(
        state
            .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
            .unwrap()
    );
    let all = state.feed_items.clone();
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("source-rust-blog");
    runtime.frame(0.0);
    runtime.click("refresh");
    assert_eq!(runtime.state.status, FeedStatus::CrawlerLoading);
    assert!(
        runtime
            .state
            .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
            .unwrap()
    );
    assert_eq!(runtime.state.selected_source, "rust-blog");
    assert_eq!(runtime.state.feed_items, all);
    runtime.frame(0.0);
    runtime.click("discover-return-feed");
    runtime.frame(0.0);
    assert_eq!(runtime.state.workspace, Workspace::Feed);
    assert!(runtime.state.crawler_fixture.is_none());
    runtime.state.prepare_crawler_quit();
}

#[test]
fn uninitialized_feed_still_loads_the_default_fixture_on_return() {
    let mut state = State::default();
    state.discover_fixture();
    state.set_workspace(Workspace::Feed);
    assert!(!state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::Refreshed);
}

#[test]
fn queued_mock_result_cannot_replace_remote_view_in_history() {
    let mut state = remote_view();
    let items = state.feed_items.clone();
    let scope = state.reading_scope.clone();
    let node = state.remote_feed_node.clone();
    state.discover_fixture();
    state.load_discover_mock();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !state.crawler_waker_ready() {
        assert!(
            std::time::Instant::now() < deadline,
            "mock result was not queued"
        );
        std::thread::yield_now();
    }
    state.set_workspace(Workspace::History);
    assert!(!state.poll_crawler_worker());
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, items);
    assert_eq!(state.reading_scope, scope);
    assert_eq!(state.remote_feed_node, node);
    assert!(state.crawler_fixture.is_none());
    state.prepare_crawler_quit();
}

#[test]
fn remote_connect_action_restores_remote_context_before_starting_request() {
    let mut state = remote_view();
    state.remote_base_url = rune::TextEdit::new("http://127.0.0.1:1");
    let items = state.feed_items.clone();
    let node = state.remote_feed_node.clone();
    let scope = state.reading_scope.clone();
    state.discover_fixture();
    state.load_discover_mock();
    assert!(
        state
            .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
            .unwrap()
    );
    state.begin_remote_refresh_with(|_| Err("synthetic connection failure".into()));
    assert_eq!(state.workspace, Workspace::Feed);
    assert_eq!(state.remote_feed_node, node);
    assert_eq!(state.reading_scope, scope);
    assert_eq!(state.feed_items, items);
    assert!(state.crawler_fixture.is_none());
    assert_eq!(state.remote_base_url.text, "http://127.0.0.1:1");
    state.cancel_remote_refresh();
    state.prepare_crawler_quit();
}

#[test]
fn cancelled_remote_result_does_not_replace_mock_or_restored_feed() {
    let mut state = remote_view();
    let items = state.feed_items.clone();
    let scope = state.reading_scope.clone();
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        started_tx.send(()).unwrap();
        release_rx.recv().unwrap();
        Ok(vec![FeedItem::new(
            "late",
            "Late",
            "https://example.test/late",
            "2026-12-20T00:00:00Z",
            "other",
        )])
    });
    started_rx
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
    state.discover_fixture();
    state.load_discover_mock();
    assert!(
        state
            .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
            .unwrap()
    );
    let mock_items = state.feed_items.clone();
    release_tx.send(()).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while state.active_remote_worker_count() != 0 {
        state.poll_remote();
        assert!(
            std::time::Instant::now() < deadline,
            "cancelled worker did not finish"
        );
        std::thread::yield_now();
    }
    state.poll_remote();
    assert_eq!(state.feed_items, mock_items);
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, items);
    assert_eq!(state.reading_scope, scope);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    state.prepare_crawler_quit();
}

#[test]
fn initial_feed_restores_default_after_mock_and_other_workspaces() {
    for workspace in [
        Workspace::History,
        Workspace::ReadingList,
        Workspace::Hidden,
    ] {
        let mut state = State::default();
        let original_scope = state.reading_scope.clone();
        state.discover_fixture();
        state.load_discover_mock();
        assert!(
            state
                .wait_and_poll_crawler_worker(std::time::Duration::from_secs(3))
                .unwrap()
        );
        let mock_items = state.feed_items.clone();
        state.set_workspace(workspace);
        assert_eq!(state.reading_scope, original_scope);
        assert!(
            state
                .feed_items
                .iter()
                .all(|item| !mock_items.iter().any(|mock| mock.id == item.id))
        );
        state.set_workspace(Workspace::Feed);
        assert_eq!(state.reading_scope, original_scope);
        assert!(!state.feed_items.is_empty());
        assert!(
            state
                .feed_items
                .iter()
                .all(|item| !mock_items.iter().any(|mock| mock.id == item.id))
        );
        assert!(state.crawler_fixture.is_none());
        state.prepare_crawler_quit();
    }
}
