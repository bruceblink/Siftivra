use rune::{Env, Runtime, TextEdit};
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::SourceOption;
use crate::remote_feed_result::{RemoteDegradedState, RemoteFeedResult};
use crate::state::{FeedColumnFilter, FeedTimeRange, FeedTypeFilter, State, Workspace};

use super::super::node_remote::NodeFeed;

const ENDPOINT: &str = "https://fixture.test";

fn article(index: usize) -> FeedItem {
    FeedItem::new(
        format!("id-{index}"),
        format!("Article {index}"),
        format!("https://example.test/articles/{index}"),
        "2026-12-23T00:00:00Z",
        "source-a",
    )
}

fn apply(state: &mut State, node_id: &str, items: Vec<FeedItem>, stale: bool) {
    let result = if stale {
        RemoteFeedResult::Stale(items)
    } else {
        RemoteFeedResult::Complete(items)
    };
    state.apply_node_feed(
        ENDPOINT.into(),
        state.selected_source.clone(),
        state.feed_time_range,
        Ok(NodeFeed {
            node: RemoteNodeIdentity::new(ENDPOINT, node_id).unwrap(),
            catalog: None,
            result,
        }),
    );
}

fn connected() -> State {
    State {
        remote_base_url: TextEdit::new(ENDPOINT),
        ..State::default()
    }
}

#[test]
fn new_items_are_counted_once_until_the_user_jumps() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1)], false);
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-a", vec![article(2), article(1)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    apply(&mut state, "node-a", vec![article(2), article(1)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    apply(
        &mut state,
        "node-a",
        vec![article(3), article(2), article(1)],
        false,
    );
    assert_eq!(state.feed_new_items_count(), 2);
}

#[test]
fn removed_truncated_and_duplicate_urls_are_not_counted_again() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1), article(2)], false);
    let mut duplicate = article(3);
    duplicate.url = article(1).url;
    apply(&mut state, "node-a", vec![duplicate, article(4)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    apply(&mut state, "node-a", vec![article(2), article(4)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    state.acknowledge_feed_new_items();
    apply(
        &mut state,
        "node-a",
        vec![article(1), article(2), article(4)],
        false,
    );
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn hiding_a_pending_article_updates_the_notice_without_refreshing() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1)], false);
    apply(&mut state, "node-a", vec![article(2), article(1)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    let pending = state
        .feed_items
        .iter()
        .find(|item| item.id == "id-2")
        .unwrap()
        .clone();
    assert!(state.set_article_reading_status(&pending, ReadingStatus::Hidden));
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn switching_back_does_not_restore_old_scope_counts() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1)], false);
    apply(&mut state, "node-a", vec![article(2), article(1)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    state.select_source("source-a");
    state.select_source("all");
    assert_eq!(state.feed_new_items_count(), 0);
    apply(
        &mut state,
        "node-a",
        vec![article(3), article(2), article(1)],
        false,
    );
    assert_eq!(state.feed_new_items_count(), 0);
    state.select_feed_type(FeedTypeFilter::Normal);
    state.select_feed_type(FeedTypeFilter::All);
    apply(&mut state, "node-a", vec![article(4), article(3)], false);
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn reconnecting_after_offline_fixture_starts_a_new_baseline() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1)], false);
    apply(&mut state, "node-a", vec![article(2), article(1)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    state.refresh_fixture();
    apply(&mut state, "node-a", vec![article(3), article(2)], false);
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn directory_selection_changes_discard_the_previous_notice() {
    let mut state = connected();
    state.select_source("source-a");
    apply(&mut state, "node-a", vec![article(1)], false);
    apply(&mut state, "node-a", vec![article(2), article(1)], false);
    assert_eq!(state.feed_new_items_count(), 1);
    state.apply_remote_sources(
        ENDPOINT.into(),
        Ok(vec![SourceOption {
            id: "source-b".into(),
            name: "Source B".into(),
        }]),
    );
    assert_eq!(state.selected_source, "all");
    // A later directory or selection can return to the old source before a
    // Feed request completes. Its previous notice must already be gone.
    state.selected_source = "source-a".into();
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-a", vec![article(3), article(2)], false);
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn partial_results_do_not_create_notices_and_stale_resets_the_baseline() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1)], false);
    state.apply_node_feed(
        ENDPOINT.into(),
        state.selected_source.clone(),
        state.feed_time_range,
        Ok(NodeFeed {
            node: RemoteNodeIdentity::new(ENDPOINT, "node-a").unwrap(),
            catalog: None,
            result: RemoteFeedResult::Degraded(RemoteDegradedState {
                items: vec![article(2)],
                errors: vec![],
                omitted_source_ids: vec!["source-b".into()],
                selected_aliases: Default::default(),
                diagnostic_page: 0,
            }),
        }),
    );
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-a", vec![article(3)], true);
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-a", vec![article(4)], false);
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn tracking_limit_reports_a_lower_bound_without_recounting() {
    let mut state = connected();
    let mut items = (0..10_000).map(article).collect::<Vec<_>>();
    apply(&mut state, "node-a", items.clone(), false);
    assert!(!state.feed_new_items_limited());
    items.push(article(10_000));
    apply(&mut state, "node-a", items.clone(), false);
    assert!(state.feed_new_items_limited());
    assert_eq!(state.feed_new_items_count(), 1);
    items.push(article(10_001));
    apply(&mut state, "node-a", items, false);
    assert_eq!(state.feed_new_items_count(), 1);
    state.acknowledge_feed_new_items();
    assert!(state.feed_new_items_limited());
}

fn row_y(runtime: &Runtime<State>, id: &str) -> Option<f32> {
    let key = format!("item-{id}");
    runtime
        .elements()
        .into_iter()
        .find(|element| !element.exiting && element.key.as_deref() == Some(&key))
        .map(|element| element.rect[1])
}

#[test]
fn scope_changes_and_incomplete_results_do_not_report_new_items() {
    let mut state = connected();
    apply(&mut state, "node-a", vec![article(1)], false);
    state.select_feed_column(FeedColumnFilter::Unknown);
    apply(&mut state, "node-a", vec![article(2)], false);
    assert_eq!(state.feed_new_items_count(), 0);
    state.select_feed_column(FeedColumnFilter::All);
    state.filter_text = TextEdit::new("Article");
    apply(&mut state, "node-a", vec![article(3)], false);
    assert_eq!(state.feed_new_items_count(), 0);
    state.select_feed_time_range(FeedTimeRange::Day);
    apply(&mut state, "node-a", vec![article(4)], false);
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-b", vec![article(5)], false);
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-b", vec![article(6)], true);
    assert_eq!(state.feed_new_items_count(), 0);
    state.apply_node_feed(
        ENDPOINT.into(),
        state.selected_source.clone(),
        state.feed_time_range,
        Err("offline".into()),
    );
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-b", vec![], false);
    assert_eq!(state.feed_new_items_count(), 0);
    apply(&mut state, "node-b", vec![article(7)], false);
    assert_eq!(state.feed_new_items_count(), 0);
    state.set_workspace(Workspace::History);
    assert_eq!(state.feed_new_items_count(), 0);
}

#[test]
fn jump_button_scrolls_the_real_viewport_without_changing_selection() {
    let mut state = connected();
    let items = (0..80).map(article).collect::<Vec<_>>();
    apply(&mut state, "node-a", items.clone(), false);
    state.selected_item = Some("id-20".into());
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    for _ in 0..12 {
        runtime.frame(1.0 / 60.0);
    }
    runtime.update(|_, tx| tx.scroll_to_instant("feed-items", 0.0, 1800.0));
    for _ in 0..12 {
        runtime.frame(1.0 / 60.0);
    }
    assert!(runtime.state.feed_scroll_offset > 1000.0);
    let anchor = runtime.state.feed_scroll_anchor_id.clone().unwrap();
    let before_y = row_y(&runtime, &anchor).unwrap();
    runtime.update(|state, _| {
        let mut updated = vec![article(100)];
        updated.extend(items);
        apply(state, "node-a", updated, false);
    });
    for _ in 0..12 {
        runtime.frame(1.0 / 60.0);
    }
    assert_eq!(runtime.state.feed_new_items_count(), 1);
    let after_y = row_y(&runtime, &anchor).unwrap();
    assert!(
        (before_y - after_y).abs() < 1.0,
        "anchor moved from {before_y} to {after_y}"
    );
    runtime.click_by_role("button", "Jump to top to view 1 newly loaded article");
    for _ in 0..12 {
        runtime.frame(1.0 / 60.0);
    }
    assert!(runtime.state.feed_scroll_offset < 1.0);
    assert_eq!(runtime.state.selected_item.as_deref(), Some("id-20"));
    assert_eq!(runtime.state.feed_new_items_count(), 0);
    let focused = runtime
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .and_then(|element| element.key);
    assert_eq!(focused.as_deref(), Some("refresh"));
    assert!(row_y(&runtime, "id-100").is_some());
}
