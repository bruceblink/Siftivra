use rune::TextEdit;
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;

use super::State;
use crate::feed::{FeedStatus, SourceOption};
use crate::state::node_reading_scope;
use crate::ui::filtered_items_for_state;

fn connected_state() -> State {
    let endpoint = "https://fixture.test";
    let node = RemoteNodeIdentity::new(endpoint, "node-a").unwrap();
    let sources = vec![
        SourceOption {
            id: "source-a".into(),
            name: "Source A".into(),
        },
        SourceOption {
            id: "source-b".into(),
            name: "Source B".into(),
        },
    ];
    State {
        remote_base_url: TextEdit::new(endpoint),
        remote_feed_endpoint: Some(endpoint.into()),
        remote_feed_node: Some(node.clone()),
        remote_source_directory_node: Some(node.clone()),
        remote_source_directory: Some((endpoint.into(), sources.clone())),
        source_options: sources,
        reading_scope: node_reading_scope(&node),
        selected_source: "source-b".into(),
        selected_item: Some("article-a".into()),
        feed_items: vec![FeedItem::new(
            "article-a",
            "Article A",
            "https://example.test/a",
            "2026-12-20T00:00:00Z",
            "source-a",
        )],
        feed_scroll_offset: 42.0,
        feed_scroll_scope: "feed|source-b".into(),
        ..State::default()
    }
}

fn assert_retained(state: &State, previous: &State) {
    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
    assert_eq!(state.selected_source, "source-b");
    assert!(state.retained_feed_source_fallback);
    assert_eq!(state.feed_items, previous.feed_items);
    assert_eq!(state.source_options, previous.source_options);
    assert_eq!(
        state.remote_source_directory,
        previous.remote_source_directory
    );
    assert_eq!(
        state.remote_source_directory_node,
        previous.remote_source_directory_node
    );
    assert_eq!(state.reading_scope, previous.reading_scope);
    assert_eq!(state.feed_scroll_offset, previous.feed_scroll_offset);
    assert_eq!(state.feed_scroll_scope, previous.feed_scroll_scope);
    assert_eq!(state.selected_item, previous.selected_item);
    assert_eq!(filtered_items_for_state(state)[0].id, "article-a");
    assert!(!state.has_remote_work());
}

#[test]
fn invalid_address_retains_visible_rows_and_requested_source() {
    let previous = connected_state();
    let mut state = connected_state();
    state.remote_base_url = TextEdit::new("file:///tmp/news");
    state.begin_remote_refresh_at(0);
    assert_retained(&state, &previous);
    assert!(matches!(&state.status, FeedStatus::RemoteError(error) if error.contains("HTTP(S)")));
}

#[test]
fn changed_address_requires_connect_without_hiding_retained_rows() {
    let previous = connected_state();
    let mut state = connected_state();
    state.remote_base_url = TextEdit::new("https://other.example");
    assert!(state.refresh_connected_feed());
    assert_retained(&state, &previous);
    assert!(
        matches!(&state.status, FeedStatus::RemoteError(error) if error.contains("connect explicitly"))
    );
}
