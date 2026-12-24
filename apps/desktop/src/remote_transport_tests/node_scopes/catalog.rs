use std::sync::atomic::Ordering;

use rune::TextEdit;

use super::{Mock, State, Workspace, settle};
use crate::feed::FeedStatus;

#[test]
fn catalog_belongs_to_the_displayed_feed_until_a_complete_refresh() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    assert!(state.displayed_source_catalog.is_none());
    state.begin_source_discovery();
    settle(&mut state);
    assert!(state.displayed_source_catalog.is_none());
    assert_eq!(
        state
            .remote_source_catalog
            .as_ref()
            .unwrap()
            .1
            .source("source-a")
            .unwrap()
            .column
            .as_deref(),
        Some("column-a")
    );
    state.begin_remote_refresh();
    settle(&mut state);
    let a = state.displayed_source_catalog.clone().unwrap();
    assert_eq!(
        a.source("source-a").unwrap().column_name.as_deref(),
        Some("Column a")
    );
    assert_eq!(a.columns[0].id, "column-a");
    assert!(a.source("unknown").is_none());

    mock.mode.store(1, Ordering::Release);
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteSourcesPendingConnection);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&a));
    assert_eq!(
        state
            .remote_source_catalog
            .as_ref()
            .unwrap()
            .1
            .source("source-b")
            .unwrap()
            .column
            .as_deref(),
        Some("column-b")
    );

    mock.mode.store(8, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&a));

    mock.mode.store(1, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    let b = state.displayed_source_catalog.clone().unwrap();
    assert!(b.source("source-a").is_none());
    assert_eq!(
        b.source("source-b").unwrap().column.as_deref(),
        Some("column-b")
    );
    state.set_workspace(Workspace::History);
    assert!(state.displayed_source_catalog.is_none());
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&b));
    state.set_workspace(Workspace::Discover);
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&b));

    mock.mode.store(4, Ordering::Release);
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&b));
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteNoSources);
    assert!(
        state
            .displayed_source_catalog
            .as_ref()
            .unwrap()
            .sources
            .is_empty()
    );
}

#[test]
fn a_new_catalog_for_the_same_node_does_not_reclassify_old_rows() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    let previous = state.displayed_source_catalog.clone().unwrap();
    mock.mode.store(6, Ordering::Release);
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&previous));
    assert!(
        state
            .remote_source_catalog
            .as_ref()
            .unwrap()
            .1
            .source("source-b")
            .is_some()
    );
    state.begin_remote_refresh();
    settle(&mut state);
    assert!(
        state
            .displayed_source_catalog
            .as_ref()
            .unwrap()
            .source("source-b")
            .is_some()
    );
    assert!(
        state
            .displayed_source_catalog
            .as_ref()
            .unwrap()
            .source("source-a")
            .is_none()
    );
}

#[test]
fn missing_column_is_distinct_from_an_unknown_source() {
    let mock = Mock::start();
    mock.mode.store(9, Ordering::Release);
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    let catalog = &state.remote_source_catalog.as_ref().unwrap().1;
    assert_eq!(catalog.source("source-b").unwrap().column, None);
    assert!(catalog.source("missing-source").is_none());
    assert_eq!(catalog.columns[0].source_ids, ["source-b"]);
}

#[test]
fn invalid_directories_never_replace_the_previous_feed_or_catalog() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    let items = state.feed_items.clone();
    let directory = state.remote_source_directory.clone();
    let catalog = state.remote_source_catalog.clone();
    let displayed = state.displayed_source_catalog.clone();
    let scope = state.reading_scope.clone();
    for mode in (10..=15).chain([17]) {
        mock.mode.store(mode, Ordering::Release);
        state.begin_source_discovery();
        settle(&mut state);
        assert!(matches!(state.status, FeedStatus::RemoteSourcesError(_)));
        state.begin_remote_refresh();
        settle(&mut state);
        assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        assert_eq!(state.feed_items, items, "mode {mode}");
        assert_eq!(state.remote_source_directory, directory, "mode {mode}");
        assert_eq!(state.remote_source_catalog, catalog, "mode {mode}");
        assert_eq!(state.displayed_source_catalog, displayed, "mode {mode}");
        assert_eq!(state.reading_scope, scope, "mode {mode}");
    }
}

#[test]
fn references_to_disabled_and_redirect_sources_use_the_full_directory() {
    let mock = Mock::start();
    mock.mode.store(16, Ordering::Release);
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    assert_eq!(state.source_options.len(), 1);
    let catalog = &state.remote_source_catalog.as_ref().unwrap().1;
    assert!(catalog.source("redirect-alias").unwrap().disabled);
    assert_eq!(
        catalog.columns[0].source_ids,
        ["source-b", "redirect-alias"]
    );
}

#[test]
fn discover_fixture_clears_display_catalog_and_restores_it_on_return() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    let displayed = state.displayed_source_catalog.clone().unwrap();
    let items = state.feed_items.clone();
    state.discover_fixture();
    assert_eq!(state.workspace, Workspace::Discover);
    assert!(state.displayed_source_catalog.is_none());
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&displayed));
    assert_eq!(state.feed_items, items);

    state.set_workspace(Workspace::Discover);
    state.apply_discover_fixture_result(Err("local fixture failed".into()));
    assert!(state.displayed_source_catalog.is_none());
    assert!(state.feed_items.is_empty());
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.displayed_source_catalog.as_ref(), Some(&displayed));
    assert_eq!(state.feed_items, items);
}
