use siftivra_core::reading::ReadingStatus;

use crate::state::{State, Workspace};
use crate::ui::filtered_items_for_state;

#[test]
fn reading_list_filters_saved_items_and_hides_hidden_items() {
    let mut state = State::default();
    state.refresh_fixture();
    let saved_id = "fixture-rust-offline";
    let read_id = "fixture-cargo-lock";

    assert!(state.set_reading_status(saved_id, ReadingStatus::Saved));
    assert!(state.set_reading_status(read_id, ReadingStatus::Read));
    assert_eq!(state.saved_count(), 1);

    state.set_workspace(Workspace::ReadingList);
    let saved_items = filtered_items_for_state(&state);
    assert_eq!(saved_items.len(), 1);
    assert_eq!(saved_items[0].id, saved_id);

    assert!(state.set_reading_status(saved_id, ReadingStatus::Hidden));
    assert!(filtered_items_for_state(&state).is_empty());

    state.set_workspace(Workspace::Hidden);
    let hidden_items = filtered_items_for_state(&state);
    assert_eq!(hidden_items.len(), 1);
    assert_eq!(hidden_items[0].id, saved_id);

    assert!(state.set_reading_status(saved_id, ReadingStatus::Unread));
    assert!(filtered_items_for_state(&state).is_empty());

    state.set_workspace(Workspace::Feed);
    let feed_items = filtered_items_for_state(&state);
    assert!(feed_items.iter().any(|item| item.id == saved_id));
    assert!(feed_items.iter().any(|item| item.id == read_id));
}

#[test]
fn reading_status_rejects_invalid_article_keys_and_workspace_resets_selection() {
    let mut state = State {
        selected_item: Some("fixture-rust-offline".to_owned()),
        feed_scroll_scope: "feed".to_owned(),
        feed_scroll_offset: 64.0,
        ..State::default()
    };
    assert!(!state.set_reading_status("bad article key", ReadingStatus::Saved));
    assert_eq!(state.reading_status("bad article key"), ReadingStatus::Unread);

    state.set_workspace(Workspace::ReadingList);
    assert_eq!(state.workspace, Workspace::ReadingList);
    assert!(state.selected_item.is_none());
    assert!(state.feed_scroll_scope.is_empty());
    assert_eq!(state.feed_scroll_offset, 0.0);
}
