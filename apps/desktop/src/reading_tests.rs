use siftivra_core::reading::{ReadingScope, ReadingStatus};

use crate::state::{State, Workspace};
use crate::ui::filtered_items_for_state;

#[test]
fn reading_list_filters_saved_items_and_hides_hidden_items() {
    let mut state = State::default();
    state.refresh_fixture();
    let saved_id = "1";
    let read_id = "2";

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
        selected_item: Some("1".to_owned()),
        feed_scroll_scope: "feed".to_owned(),
        feed_scroll_offset: 64.0,
        ..State::default()
    };
    assert!(!state.set_reading_status("bad article key", ReadingStatus::Saved));
    assert_eq!(
        state.reading_status("bad article key"),
        ReadingStatus::Unread
    );

    state.set_workspace(Workspace::ReadingList);
    assert_eq!(state.workspace, Workspace::ReadingList);
    assert!(state.selected_item.is_none());
    assert!(state.feed_scroll_scope.is_empty());
    assert_eq!(state.feed_scroll_offset, 0.0);
}

#[test]
fn reading_actions_are_mutually_exclusive_across_workspaces() {
    let mut state = State::default();
    state.refresh_fixture();
    let article_id = "1";

    assert_eq!(state.reading_status(article_id), ReadingStatus::Unread);
    assert!(state.set_reading_status(article_id, ReadingStatus::Saved));
    assert_eq!(state.reading_status(article_id), ReadingStatus::Saved);
    assert_eq!(state.saved_count(), 1);

    state.set_workspace(Workspace::ReadingList);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
    assert_eq!(filtered_items_for_state(&state)[0].id, article_id);

    assert!(state.set_reading_status(article_id, ReadingStatus::Read));
    assert_eq!(state.reading_status(article_id), ReadingStatus::Read);
    assert_eq!(state.saved_count(), 0);
    assert!(filtered_items_for_state(&state).is_empty());

    state.set_workspace(Workspace::Feed);
    assert!(
        filtered_items_for_state(&state)
            .iter()
            .any(|item| item.id == article_id)
    );
    assert!(state.set_reading_status(article_id, ReadingStatus::Hidden));
    assert_eq!(state.reading_status(article_id), ReadingStatus::Hidden);
    assert_eq!(state.saved_count(), 0);

    state.set_workspace(Workspace::Hidden);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
    assert_eq!(filtered_items_for_state(&state)[0].id, article_id);

    assert!(state.set_reading_status(article_id, ReadingStatus::Unread));
    assert_eq!(state.reading_status(article_id), ReadingStatus::Unread);
    assert!(filtered_items_for_state(&state).is_empty());
}

#[test]
fn reading_scope_change_does_not_leak_status_or_counts() {
    let mut state = State::default();
    state.refresh_fixture();
    let article_id = "1";
    let first_scope = state.reading_scope.clone();
    let second_scope = ReadingScope::new("desktop", "local", "secondary")
        .expect("secondary reading scope is valid");

    assert!(state.set_reading_status(article_id, ReadingStatus::Saved));
    assert_eq!(state.saved_count(), 1);

    state.reading_scope = second_scope.clone();
    assert_eq!(state.reading_status(article_id), ReadingStatus::Unread);
    assert_eq!(state.saved_count(), 0);
    state.set_workspace(Workspace::ReadingList);
    assert!(filtered_items_for_state(&state).is_empty());

    assert!(state.set_reading_status(article_id, ReadingStatus::Saved));
    assert_eq!(state.saved_count(), 1);
    state.reading_scope = first_scope.clone();
    assert_eq!(state.reading_status(article_id), ReadingStatus::Saved);
    assert_eq!(state.saved_count(), 1);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
}
