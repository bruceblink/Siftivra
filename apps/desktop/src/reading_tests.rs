use siftivra_core::feed::FeedItem;
use siftivra_core::reading::{ReadingScope, ReadingStatus};

use crate::state::{State, Workspace};
use crate::ui::filtered_items_for_state;

fn fixture_article(state: &State, id: &str) -> FeedItem {
    state
        .feed_items
        .iter()
        .find(|item| item.id == id)
        .unwrap()
        .clone()
}

#[test]
fn reading_list_filters_saved_items_and_hides_hidden_items() {
    let mut state = State::default();
    state.refresh_fixture();
    let saved = fixture_article(&state, "1");
    let read = fixture_article(&state, "2");

    assert!(state.set_article_reading_status(&saved, ReadingStatus::Saved));
    assert!(state.set_article_reading_status(&read, ReadingStatus::Read));
    assert_eq!(state.article_saved_count(), 1);

    state.set_workspace(Workspace::ReadingList);
    let saved_items = filtered_items_for_state(&state);
    assert_eq!(saved_items.len(), 1);
    assert_eq!(saved_items[0].url, saved.url);

    assert!(state.set_article_reading_status(&saved, ReadingStatus::Hidden));
    assert!(state.article_action_active(&saved, ReadingStatus::Saved));
    assert!(state.toggle_article_reading(&saved, ReadingStatus::Saved));
    assert!(filtered_items_for_state(&state).is_empty());

    state.set_workspace(Workspace::Hidden);
    let hidden_items = filtered_items_for_state(&state);
    assert_eq!(hidden_items.len(), 1);
    assert_eq!(hidden_items[0].url, saved.url);

    assert!(state.toggle_article_reading(&saved, ReadingStatus::Hidden));
    assert!(filtered_items_for_state(&state).is_empty());

    state.set_workspace(Workspace::Feed);
    let feed_items = filtered_items_for_state(&state);
    assert!(feed_items.iter().any(|item| item.url == saved.url));
    assert!(feed_items.iter().any(|item| item.url == read.url));
    assert!(state.article_action_active(&read, ReadingStatus::Read));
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
    let invalid = FeedItem::new("valid-id", "Invalid", "not a URL", "", "rss");
    assert!(!state.set_article_reading_status(&invalid, ReadingStatus::Saved));
    assert!(!state.article_action_active(&invalid, ReadingStatus::Saved));

    state.set_workspace(Workspace::ReadingList);
    assert_eq!(state.workspace, Workspace::ReadingList);
    assert!(state.selected_item.is_none());
    assert!(state.feed_scroll_scope.is_empty());
    assert_eq!(state.feed_scroll_offset, 0.0);
}

#[test]
fn reading_actions_remain_independent_across_workspaces() {
    let mut state = State::default();
    state.refresh_fixture();
    let article = fixture_article(&state, "1");

    assert_eq!(
        state.article_reading_status(&article),
        ReadingStatus::Unread
    );
    assert!(state.set_article_reading_status(&article, ReadingStatus::Saved));
    assert!(state.article_action_active(&article, ReadingStatus::Saved));
    assert_eq!(state.article_saved_count(), 1);

    state.set_workspace(Workspace::ReadingList);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
    assert_eq!(filtered_items_for_state(&state)[0].url, article.url);

    assert!(state.set_article_reading_status(&article, ReadingStatus::Read));
    assert!(state.article_action_active(&article, ReadingStatus::Read));
    assert!(state.article_action_active(&article, ReadingStatus::Saved));
    assert_eq!(state.article_saved_count(), 1);
    assert_eq!(filtered_items_for_state(&state).len(), 1);

    state.set_workspace(Workspace::Feed);
    assert!(
        filtered_items_for_state(&state)
            .iter()
            .any(|item| item.url == article.url)
    );
    assert!(state.set_article_reading_status(&article, ReadingStatus::Hidden));
    assert!(state.article_action_active(&article, ReadingStatus::Hidden));
    assert!(state.article_action_active(&article, ReadingStatus::Read));
    assert!(state.article_action_active(&article, ReadingStatus::Saved));
    assert_eq!(state.article_saved_count(), 1);

    state.set_workspace(Workspace::Hidden);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
    assert_eq!(filtered_items_for_state(&state)[0].url, article.url);

    assert!(state.toggle_article_reading(&article, ReadingStatus::Hidden));
    assert!(!state.article_action_active(&article, ReadingStatus::Hidden));
    assert!(state.article_action_active(&article, ReadingStatus::Read));
    assert!(state.article_action_active(&article, ReadingStatus::Saved));
    assert!(filtered_items_for_state(&state).is_empty());
}

#[test]
fn reading_scope_change_does_not_leak_status_or_counts() {
    let mut state = State::default();
    state.refresh_fixture();
    let article = fixture_article(&state, "1");
    let first_scope = state.reading_scope.clone();
    let second_scope = ReadingScope::new("desktop", "local", "secondary").unwrap();

    assert!(state.set_article_reading_status(&article, ReadingStatus::Saved));
    assert_eq!(state.article_saved_count(), 1);
    state.use_reading_scope(second_scope);
    assert_eq!(
        state.article_reading_status(&article),
        ReadingStatus::Unread
    );
    assert_eq!(state.article_saved_count(), 0);
    state.set_workspace(Workspace::ReadingList);
    assert!(filtered_items_for_state(&state).is_empty());

    assert!(state.set_article_reading_status(&article, ReadingStatus::Saved));
    assert_eq!(state.article_saved_count(), 1);
    state.use_reading_scope(first_scope);
    assert!(state.article_action_active(&article, ReadingStatus::Saved));
    assert_eq!(state.article_saved_count(), 1);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
}

#[test]
fn later_workspace_keeps_saved_and_hidden_decisions_independent() {
    let mut state = State::default();
    state.refresh_fixture();
    let article = fixture_article(&state, "1");
    let scope = state.reading_scope.clone();
    let other = ReadingScope::new("desktop", "local", "secondary").unwrap();

    assert!(state.set_article_reading_status(&article, ReadingStatus::Saved));
    assert!(!state.toggle_article_later_in_scope(&article, &other));
    assert!(state.toggle_article_later_in_scope(&article, &scope));
    assert!(state.article_later_at(&article).is_some());
    state.set_workspace(Workspace::Later);
    let items = filtered_items_for_state(&state);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].url, article.url);
    let listed = items[0].clone();
    assert!(state.article_display_id(&listed).is_some());
    assert!(state.toggle_article_later_in_scope(&listed, &scope));
    assert!(filtered_items_for_state(&state).is_empty());
    assert!(state.article_action_active(&article, ReadingStatus::Saved));
    state.set_workspace(Workspace::ReadingList);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
    assert!(state.toggle_article_later_in_scope(&listed, &scope));
    state.use_reading_scope(other);
    state.set_workspace(Workspace::Later);
    assert!(filtered_items_for_state(&state).is_empty());
    assert!(!state.toggle_article_later_in_scope(&listed, &scope));
    state.use_reading_scope(scope);
    assert_eq!(filtered_items_for_state(&state).len(), 1);
    assert!(state.set_article_reading_status(&listed, ReadingStatus::Hidden));
    assert!(state.article_action_active(&listed, ReadingStatus::Hidden));
    assert!(state.article_later_at(&listed).is_some());
}
