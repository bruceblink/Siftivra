use std::sync::atomic::Ordering;

use rune::TextEdit;

use super::{Mock, State, Workspace, settle};
use crate::state::{FeedColumnFilter, FeedTypeFilter};
use crate::ui::filtered_items_for_state;

#[test]
fn empty_source_then_selecting_another_waits_for_explicit_refresh() {
    let mock = Mock::start();
    mock.mode.store(21, Ordering::Release);
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(state.source_options.len(), 2);
    mock.paths();

    state.select_source("source-a");
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.status, crate::feed::FeedStatus::RemoteRefreshed);
    assert!(state.feed_items.is_empty());
    assert_eq!(
        state
            .source_options
            .iter()
            .map(|source| source.id.as_str())
            .collect::<Vec<_>>(),
        ["source-a", "source-z"]
    );
    assert_eq!(
        mock.paths(),
        ["/api/v1/node", "/api/v1/sources/batch:source-a"]
    );

    state.select_source("source-z");
    assert!(filtered_items_for_state(&state).is_empty());
    assert!(mock.paths().is_empty());
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(
        mock.paths(),
        ["/api/v1/node", "/api/v1/sources/batch:source-z"]
    );
    assert_eq!(
        filtered_items_for_state(&state)
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        ["newer"]
    );
}

#[test]
fn source_types_filter_the_displayed_representative_without_requests() {
    let mock = Mock::start();
    mock.mode.store(18, Ordering::Release);
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.select_source(crate::feed::ALL_SOURCES);
    state.begin_remote_refresh();
    settle(&mut state);
    assert!(
        mock.paths()
            .iter()
            .any(|path| path.starts_with("/api/v1/sources/batch:"))
    );
    state.select_feed_type(FeedTypeFilter::Normal);
    assert!(filtered_items_for_state(&state).is_empty());
    state.select_feed_type(FeedTypeFilter::Hottest);
    state.select_feed_column(FeedColumnFilter::Column("world".into()));
    state.select_source("source-a");
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");
    state.filter_text.text = "no match".into();
    assert!(filtered_items_for_state(&state).is_empty());
    state.filter_text.text.clear();
    state.set_workspace(Workspace::History);
    state.set_workspace(Workspace::Feed);
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");
    assert!(mock.paths().is_empty());

    mock.mode.store(8, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.feed_type_filter, FeedTypeFilter::Hottest);
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");

    mock.mode.store(1, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.feed_type_filter, FeedTypeFilter::All);
    assert_eq!(filtered_items_for_state(&state)[0].id, "shared-article");
}

#[test]
fn columns_filter_the_displayed_representative_without_requests() {
    let mock = Mock::start();
    mock.mode.store(18, Ordering::Release);
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.select_source(crate::feed::ALL_SOURCES);
    state.begin_remote_refresh();
    settle(&mut state);
    let paths = mock.paths();
    assert!(
        paths
            .iter()
            .any(|path| path.starts_with("/api/v1/sources/batch:"))
    );
    assert_eq!(state.feed_items.len(), 1);
    assert_eq!(
        state.feed_items[0].representative_source_id.as_deref(),
        Some("source-z")
    );
    assert_eq!(state.feed_items[0].source_ids.len(), 2);

    state.select_feed_column(FeedColumnFilter::Column("tech".into()));
    assert!(filtered_items_for_state(&state).is_empty());
    state.select_feed_column(FeedColumnFilter::Column("world".into()));
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");
    state.select_source("source-a");
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");
    assert!(mock.paths().is_empty());

    state.set_workspace(Workspace::History);
    state.set_workspace(Workspace::Feed);
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");
    mock.mode.store(8, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(filtered_items_for_state(&state)[0].id, "newer");
    assert_eq!(state.selected_source, "source-a");

    mock.mode.store(1, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.feed_column_filter, FeedColumnFilter::All);
    assert_eq!(filtered_items_for_state(&state)[0].id, "shared-article");
}

#[test]
fn refresh_clears_only_selection_no_longer_visible_in_the_column() {
    for changed_mode in [19, 20] {
        let mock = Mock::start();
        mock.mode.store(18, Ordering::Release);
        let mut state = State {
            remote_base_url: TextEdit::new(mock.url.clone()),
            ..State::default()
        };
        state.begin_source_discovery();
        settle(&mut state);
        state.select_source(crate::feed::ALL_SOURCES);
        state.begin_remote_refresh();
        settle(&mut state);
        state.select_feed_column(FeedColumnFilter::Column("world".into()));
        state.selected_item = Some("newer".into());

        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.selected_item.as_deref(), Some("newer"));
        assert_eq!(filtered_items_for_state(&state).len(), 1);

        mock.mode.store(changed_mode, Ordering::Release);
        state.begin_source_discovery();
        settle(&mut state);
        assert_eq!(filtered_items_for_state(&state).len(), 1);
        state.begin_remote_refresh();
        settle(&mut state);
        assert!(filtered_items_for_state(&state).is_empty());
        assert!(state.selected_item.is_none());
        assert_eq!(
            state.feed_column_filter,
            FeedColumnFilter::Column("world".into())
        );
    }
}
