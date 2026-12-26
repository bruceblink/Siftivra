use siftivra_core::feed::FeedItem;

use super::{ALL_SOURCES, CrawlerFixture, FeedStatus, RemoteFeedResult, State};
use crate::state::FeedTimeRange;
use crate::state::Workspace;

fn item(id: &str, source: &str, date: &str) -> FeedItem {
    FeedItem::new(id, id, format!("https://example.test/{id}"), date, source)
}

fn apply(state: &mut State, source: &str, items: Vec<FeedItem>) {
    state.crawler_fixture.as_mut().unwrap().pending_source = Some(source.to_owned());
    state.apply_crawler_result_at(Ok(RemoteFeedResult::Complete(items)), 1_797_735_600_000);
    assert_eq!(state.status, FeedStatus::Refreshed);
}

#[test]
fn time_filter_preserves_full_source_cache_across_single_source_and_empty_refreshes() {
    let mut state = State {
        crawler_fixture: Some(CrawlerFixture {
            discovery: crate::crawler_batch::DiscoveryMode::None,
            endpoints: Vec::new(),
            observed_at_millis: 1_797_735_600_000,
            pending_source: None,
            pending_time_ms: None,
            source_items: Default::default(),
            merged_items: Vec::new(),
            refresh_scope: None,
            discovery_ids: None,
            discovery_limit: None,
        }),
        ..State::default()
    };
    state.select_feed_time_range(FeedTimeRange::Day);
    apply(
        &mut state,
        ALL_SOURCES,
        vec![
            item("old", "a", "2026-12-19T02:59:59Z"),
            item("boundary", "a", "2026-12-19T03:00:00Z"),
            item("recent", "b", "2026-12-20T02:00:00Z"),
        ],
    );
    let ids = |state: &State| {
        let mut ids = state
            .feed_items
            .iter()
            .map(|item| item.id.clone())
            .collect::<Vec<_>>();
        ids.sort();
        ids
    };
    assert_eq!(ids(&state), ["boundary", "recent"]);
    assert_eq!(state.displayed_feed_time_range, Some(FeedTimeRange::Day));
    assert_eq!(
        state.crawler_fixture.as_ref().unwrap().merged_items.len(),
        3
    );
    apply(&mut state, "b", Vec::new());
    assert_eq!(ids(&state), ["boundary"]);
    state.select_feed_time_range(FeedTimeRange::All);
    apply(&mut state, "b", Vec::new());
    assert_eq!(ids(&state), ["boundary", "old"]);
    apply(&mut state, ALL_SOURCES, Vec::new());
    assert!(state.feed_items.is_empty());
    assert!(
        state
            .crawler_fixture
            .as_ref()
            .unwrap()
            .merged_items
            .is_empty()
    );
    assert_eq!(state.displayed_feed_time_range, Some(FeedTimeRange::All));
}

#[test]
fn discover_and_history_restore_the_displayed_filtered_snapshot() {
    for via_history in [false, true] {
        let mut state = State {
            crawler_fixture: Some(CrawlerFixture {
                discovery: crate::crawler_batch::DiscoveryMode::None,
                endpoints: Vec::new(),
                observed_at_millis: 1_797_735_600_000,
                pending_source: None,
                pending_time_ms: None,
                source_items: Default::default(),
                merged_items: Vec::new(),
                refresh_scope: None,
                discovery_ids: None,
                discovery_limit: None,
            }),
            ..State::default()
        };
        state.select_feed_time_range(FeedTimeRange::Day);
        apply(
            &mut state,
            ALL_SOURCES,
            vec![
                item("old", "a", "2026-12-19T02:59:59Z"),
                item("boundary", "a", "2026-12-19T03:00:00Z"),
            ],
        );
        let displayed = state.feed_items.clone();
        state.selected_item = Some("boundary".into());
        let anchor = siftivra_core::virtual_feed::ScrollAnchor::new(
            siftivra_core::virtual_feed::RowKey::new(0),
            12.0,
        );
        state.feed_scroll_anchor = Some(anchor);
        state.feed_scroll_anchor_id = Some("boundary".into());
        state.feed_scroll_offset = 12.0;
        state.feed_scroll_scope = "feed-scope".into();
        state.select_feed_time_range(FeedTimeRange::Week);
        state.discover_fixture();
        if via_history {
            state.set_workspace(Workspace::History);
        }
        state.set_workspace(Workspace::Feed);
        assert_eq!(state.feed_items, displayed);
        assert_eq!(state.displayed_feed_time_range, Some(FeedTimeRange::Day));
        assert_eq!(state.feed_time_range, FeedTimeRange::Week);
        assert_eq!(state.selected_item.as_deref(), Some("boundary"));
        assert_eq!(state.feed_scroll_anchor, Some(anchor));
        assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("boundary"));
        assert_eq!(state.feed_scroll_offset, 12.0);
        assert_eq!(state.feed_scroll_scope, "feed-scope");
        assert!(!state.has_remote_work());
        assert!(state.crawler_worker.is_none());
        assert_eq!(
            state.crawler_fixture.as_ref().unwrap().merged_items.len(),
            2
        );
        state.apply_crawler_result(Err("synthetic failure".into()));
        assert_eq!(state.feed_items, displayed);
        assert_eq!(state.displayed_feed_time_range, Some(FeedTimeRange::Day));
    }
}

#[test]
fn result_uses_the_captured_request_time_even_when_it_arrives_later() {
    let mut state = State {
        crawler_fixture: Some(CrawlerFixture {
            discovery: crate::crawler_batch::DiscoveryMode::None,
            endpoints: Vec::new(),
            observed_at_millis: 1_797_735_600_000,
            pending_source: Some(ALL_SOURCES.into()),
            pending_time_ms: Some(1_797_735_600_000),
            source_items: Default::default(),
            merged_items: Vec::new(),
            refresh_scope: None,
            discovery_ids: None,
            discovery_limit: None,
        }),
        ..State::default()
    };
    state.select_feed_time_range(FeedTimeRange::Day);
    state.apply_crawler_result(Ok(RemoteFeedResult::Complete(vec![
        item("old", "a", "2026-12-19T02:59:59Z"),
        item("boundary", "a", "2026-12-19T03:00:00Z"),
    ])));
    assert_eq!(state.feed_items.len(), 1);
    assert_eq!(state.feed_items[0].id, "boundary");
    assert!(
        state
            .crawler_fixture
            .as_ref()
            .unwrap()
            .pending_time_ms
            .is_none()
    );
}
