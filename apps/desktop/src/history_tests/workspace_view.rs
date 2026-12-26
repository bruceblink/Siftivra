use rune::TextEdit;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;
use std::sync::mpsc;
use std::time::Duration;

use super::{history_item, wait_for_poll};
use crate::feed::{ALL_SOURCES, FeedStatus, HistorySearchResult, SourceOption};
use crate::state::{State, Workspace};

#[test]
fn entering_history_starts_with_an_empty_archive_list() {
    let mut state = State {
        feed_items: vec![FeedItem::new(
            "feed-article",
            "Feed article",
            "https://example.test/feed-article",
            "2026-12-20T03:00:00Z",
            "feed-source",
        )],
        source_options: vec![SourceOption {
            id: "feed-source".to_owned(),
            name: "Feed source".to_owned(),
        }],
        selected_source: "feed-source".to_owned(),
        status: FeedStatus::RemoteRefreshed,
        refreshed: true,
        ..State::default()
    };

    state.set_workspace(Workspace::History);

    assert!(state.feed_items.is_empty());
    assert!(state.source_options.is_empty());
    assert_eq!(state.selected_source, ALL_SOURCES);
    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
}

#[test]
fn history_search_does_not_replace_the_saved_feed_view_or_reading_scope() {
    let shared_feed_item = FeedItem::new(
        "shared-id",
        "Feed version of the article",
        "https://example.test/feed-version",
        "2026-12-20T03:00:00Z",
        "feed-source",
    );
    let hidden_feed_item = FeedItem::new(
        "feed-hidden",
        "Hidden feed article",
        "https://example.test/feed-hidden",
        "2026-12-20T03:00:00Z",
        "feed-source",
    );
    let mut state = State {
        remote_base_url: TextEdit::new("https://history.example"),
        feed_items: vec![shared_feed_item.clone(), hidden_feed_item.clone()],
        source_options: vec![SourceOption {
            id: "feed-source".to_owned(),
            name: "Feed source".to_owned(),
        }],
        selected_source: "feed-source".to_owned(),
        status: FeedStatus::RemoteRefreshed,
        refreshed: true,
        ..State::default()
    };
    state.use_endpoint_reading_scope("https://feed.example");
    let feed_scope = state.reading_scope.clone();
    assert!(state.set_article_reading_status(&shared_feed_item, ReadingStatus::Saved));
    assert!(state.set_article_reading_status(&hidden_feed_item, ReadingStatus::Hidden));

    state.set_workspace(Workspace::History);
    assert!(state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::Idle);
    assert_eq!(
        state.article_reading_status(&shared_feed_item),
        ReadingStatus::Unread
    );

    state.begin_history_refresh_with_snapshot("rust", |base_url, query| {
        assert_eq!(base_url, "https://history.example");
        assert_eq!(query, "rust");
        Ok(HistorySearchResult {
            search_mode: None,
            items: vec![history_item("shared-id")],
            event_ids: [("shared-id".to_owned(), "history-event".to_owned())].into(),
            snapshot: None,
            dropped_rows: 0,
        })
    });
    wait_for_poll(&mut state);

    assert_eq!(state.feed_items, [history_item("shared-id")]);
    assert_eq!(
        state.history_event_id_for_article("shared-id"),
        Some("history-event")
    );
    let history = state.feed_items[0].clone();
    assert_eq!(
        state.article_reading_status(&history),
        ReadingStatus::Unread
    );
    assert!(state.set_article_reading_status(&history, ReadingStatus::Read));
    assert!(state.article_action_active(&history, ReadingStatus::Read));

    state.set_workspace(Workspace::ReadingList);

    assert_eq!(
        state.feed_items,
        [shared_feed_item.clone(), hidden_feed_item.clone()]
    );
    assert_eq!(state.source_options[0].id, "feed-source");
    assert_eq!(state.selected_source, "feed-source");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(state.refreshed);
    assert_eq!(state.reading_scope, feed_scope);
    assert_eq!(
        state.article_reading_status(&shared_feed_item),
        ReadingStatus::Saved
    );
    assert!(
        crate::ui::filtered_items_for_state(&state)
            .iter()
            .any(|item| item.url == shared_feed_item.url)
    );
    assert!(state.selected_item.is_none());
    assert!(state.history_event_ids.is_empty());
    assert!(state.remote_result.is_none());

    state.set_workspace(Workspace::Hidden);
    assert_eq!(
        state.feed_items,
        [shared_feed_item.clone(), hidden_feed_item.clone()]
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.selected_source, "feed-source");
    assert_eq!(
        crate::ui::filtered_items_for_state(&state)
            .into_iter()
            .map(|item| item.url.as_str())
            .collect::<Vec<_>>(),
        [hidden_feed_item.url.as_str()]
    );
}

#[test]
fn legal_empty_and_failed_history_searches_preserve_the_feed_view() {
    let feed_item = history_item("feed-article");
    let mut state = State {
        remote_base_url: TextEdit::new("https://history.example"),
        feed_items: vec![feed_item.clone()],
        source_options: vec![SourceOption {
            id: "history-source".to_owned(),
            name: "Feed source".to_owned(),
        }],
        selected_source: "history-source".to_owned(),
        status: FeedStatus::Stale,
        ..State::default()
    };
    state.set_workspace(Workspace::History);
    state.begin_history_refresh_with("empty", |_, _| Ok(Vec::new()));
    wait_for_poll(&mut state);
    assert!(state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);

    state.begin_history_refresh_with("failed", |_, _| Err("mock HTTP 503".to_owned()));
    wait_for_poll(&mut state);
    assert!(state.feed_items.is_empty());
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));

    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, [feed_item]);
    assert_eq!(state.source_options[0].id, "history-source");
    assert_eq!(state.selected_source, "history-source");
    assert_eq!(state.status, FeedStatus::Stale);
    assert!(state.remote_result.is_none());
}

#[test]
fn explicit_connect_from_history_returns_to_feed_before_loading() {
    let feed_item = FeedItem::new(
        "feed-article",
        "Existing Feed article",
        "https://example.test/feed-article",
        "2026-12-20T03:00:00Z",
        "feed-source",
    );
    let history_item = history_item("history-article");
    let mut state = State {
        remote_base_url: TextEdit::new("https://connect.example"),
        feed_items: vec![feed_item.clone()],
        source_options: vec![SourceOption {
            id: "feed-source".to_owned(),
            name: "Feed source".to_owned(),
        }],
        selected_source: "feed-source".to_owned(),
        status: FeedStatus::RemoteRefreshed,
        ..State::default()
    };
    state.set_workspace(Workspace::History);
    state.apply_history_result(
        "https://connect.example".to_owned(),
        "rust".to_owned(),
        Ok(HistorySearchResult::session_only(vec![history_item])),
    );

    state.begin_remote_refresh_with(|base_url| {
        assert_eq!(base_url, "https://connect.example");
        Ok(vec![FeedItem::new(
            "connected-article",
            "Connected Feed article",
            "https://example.test/connected-article",
            "2026-12-20T03:00:00Z",
            "connected-source",
        )])
    });

    assert_eq!(state.workspace, Workspace::Feed);
    assert_eq!(state.feed_items, [feed_item]);
    assert_eq!(state.status, FeedStatus::RemoteLoading);
    wait_for_poll(&mut state);

    assert_eq!(state.feed_items[0].id, "connected-article");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
}

#[test]
fn source_discovery_from_history_restores_feed_before_updating_sources() {
    let feed_item = history_item("feed-article");
    let mut state = State {
        remote_base_url: TextEdit::new("https://sources.example"),
        feed_items: vec![feed_item.clone()],
        source_options: vec![SourceOption {
            id: "history-source".to_owned(),
            name: "Feed source".to_owned(),
        }],
        selected_source: "history-source".to_owned(),
        status: FeedStatus::Stale,
        ..State::default()
    };
    state.set_workspace(Workspace::History);
    state.apply_history_result(
        "https://sources.example".to_owned(),
        "rust".to_owned(),
        Ok(HistorySearchResult::session_only(vec![history_item(
            "history-article",
        )])),
    );

    state.begin_source_discovery_with(|base_url| {
        assert_eq!(base_url, "https://sources.example");
        Ok(vec![SourceOption {
            id: "discovered-source".to_owned(),
            name: "Discovered source".to_owned(),
        }])
    });
    assert_eq!(state.workspace, Workspace::Feed);
    assert_eq!(state.feed_items, [feed_item]);
    wait_for_poll(&mut state);

    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    assert_eq!(state.feed_items[0].id, "feed-article");
    assert_eq!(state.source_options[0].id, "discovered-source");
}

#[test]
fn leaving_history_during_feed_loading_restores_the_previous_stable_status() {
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let feed_item = history_item("feed-article");
    let mut state = State {
        remote_base_url: TextEdit::new("https://feed.example"),
        feed_items: vec![feed_item.clone()],
        status: FeedStatus::Stale,
        ..State::default()
    };
    state.begin_remote_refresh_with(move |_| {
        started_tx.send(()).expect("Feed worker start notification");
        release_rx.recv().expect("Feed worker release signal");
        done_tx
            .send(())
            .expect("Feed worker completion notification");
        Ok(Vec::new())
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("Feed worker started");

    state.set_workspace(Workspace::History);
    state.set_workspace(Workspace::Feed);

    assert_eq!(state.feed_items, [feed_item]);
    assert_eq!(state.status, FeedStatus::Stale);
    assert!(state.remote_result.is_none());

    release_tx.send(()).expect("release Feed worker");
    done_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("Feed worker completed");
    assert_eq!(state.status, FeedStatus::Stale);
}
