use rune::{Key, KeyEvent, TextEdit, Tx};

use super::ui_geometry::{
    MIN_FEED_WIDTH, ResponsiveLayout, responsive_geometry, responsive_layout, toolbar_stacks,
};
use super::{empty_state_label, status_message, status_notice_label};
use crate::design_system::Appearance;
use crate::feed::{FeedStatus, history_request};
use crate::history_state::{HistoryCacheDisplay, HistoryCacheFreshness, history_fixture_scene};
use crate::remote_feed_result::{RemoteDegradedState, RemoteErrorDetail, RemoteFeedResult};
use crate::state::{State, Workspace};
use crate::ui::{filtered_items_for_state, on_key};
use crate::{COMPACT_BREAKPOINT, WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};

#[path = "ui_layout_tests/history_event_keyboard.rs"]
mod history_event_keyboard;
#[path = "ui_layout_tests/history_inspector_style.rs"]
mod history_inspector_style;
#[path = "ui_layout_tests/history_results_notice.rs"]
mod history_results_notice;

#[test]
fn responsive_thresholds_match_the_compact_breakpoint() {
    assert_eq!(
        responsive_layout(COMPACT_BREAKPOINT.0, COMPACT_BREAKPOINT.1),
        ResponsiveLayout {
            compact_width: false,
            compact_height: false,
        }
    );
    assert_eq!(
        responsive_layout(COMPACT_BREAKPOINT.0 - 1.0, COMPACT_BREAKPOINT.1),
        ResponsiveLayout {
            compact_width: true,
            compact_height: false,
        }
    );
    assert_eq!(
        responsive_layout(COMPACT_BREAKPOINT.0, COMPACT_BREAKPOINT.1 - 1.0),
        ResponsiveLayout {
            compact_width: false,
            compact_height: true,
        }
    );
}

#[test]
fn native_minimum_is_inside_the_compact_layout() {
    assert_eq!(
        responsive_layout(WINDOW_MIN_SIZE.0, WINDOW_MIN_SIZE.1),
        ResponsiveLayout {
            compact_width: true,
            compact_height: true,
        }
    );
}

#[test]
fn initial_window_keeps_wide_columns_with_compact_height() {
    assert_eq!(
        responsive_layout(WINDOW_INITIAL_SIZE.0, WINDOW_INITIAL_SIZE.1),
        ResponsiveLayout {
            compact_width: false,
            compact_height: true,
        }
    );
    let geometry = responsive_geometry(WINDOW_INITIAL_SIZE.0, WINDOW_INITIAL_SIZE.1);
    assert!(geometry.feed_width >= MIN_FEED_WIDTH);
    assert!(geometry.detail_width >= geometry.feed_width);
    assert_eq!(geometry.feed_min_height, 0.0);
    assert_eq!(geometry.rail_min_height, 0.0);
}

#[test]
fn sidebar_defaults_fit_compact_and_wide_windows() {
    for (width, expected) in [
        (720.0, 160.0),
        (960.0, 172.0),
        (1200.0, 180.0),
        (1280.0, 184.0),
        (1440.0, 192.0),
        (1600.0, 200.0),
        (1920.0, 216.0),
        (2400.0, 240.0),
    ] {
        assert!((responsive_geometry(width, 900.0).sidebar_width - expected).abs() < 0.01);
    }
}

#[test]
fn narrow_wide_feed_stacks_toolbar_rows_before_the_status_can_overflow() {
    let narrow = responsive_geometry(1280.0, 820.0);
    assert!(!narrow.layout.compact_width);
    assert!(narrow.feed_width < super::ui_geometry::TOOLBAR_STACK_WIDTH);
    assert!(toolbar_stacks(narrow.layout, narrow.feed_width));

    let reference = responsive_geometry(1600.0, 989.0);
    assert!(!toolbar_stacks(reference.layout, reference.feed_width));
}

#[test]
fn representative_sizes_keep_a_nonzero_feed_column_for_each_workspace_and_theme() {
    let sizes = [
        WINDOW_INITIAL_SIZE,
        COMPACT_BREAKPOINT,
        (COMPACT_BREAKPOINT.0 - 1.0, COMPACT_BREAKPOINT.1),
        (WINDOW_MIN_SIZE.0, WINDOW_MIN_SIZE.1),
        (WINDOW_MIN_SIZE.0, COMPACT_BREAKPOINT.1 - 1.0),
    ];
    let workspaces = [
        Workspace::Feed,
        Workspace::Discover,
        Workspace::History,
        Workspace::ReadingList,
        Workspace::Later,
        Workspace::Hidden,
    ];

    for appearance in [Appearance::Dark, Appearance::Light] {
        let _theme = crate::design_system::ThemeTokens::for_mode(appearance);
        for (width, height) in sizes {
            let geometry = responsive_geometry(width, height);
            let layout = responsive_layout(width, height);
            assert_eq!(geometry.layout, layout);
            assert!(
                geometry.feed_width.is_finite() && geometry.feed_width >= MIN_FEED_WIDTH,
                "feed column must remain positive at {width}x{height}"
            );
            assert!(geometry.detail_width > 0.0);
            // The reference workbench gives the article inspector the larger
            // share of the wide window; the feed remains a bounded timeline.
            assert!(layout.compact_width || geometry.detail_width >= geometry.feed_width);
            assert_eq!(geometry.feed_min_height > 0.0, layout.compact_width);
            assert_eq!(geometry.rail_min_height > 0.0, layout.compact_width);
            assert_eq!(geometry.history_rail_min_height > 0.0, layout.compact_width);
            for workspace in workspaces {
                let mut state = State {
                    appearance,
                    ..State::default()
                };
                state.set_workspace(workspace);
                assert_eq!(state.workspace, workspace);
                assert!(state.selected_item.is_none());
            }
        }
    }
}

#[test]
fn compact_workspace_scroll_contract_has_positive_viewports() {
    let geometry = responsive_geometry(WINDOW_MIN_SIZE.0, WINDOW_MIN_SIZE.1);
    assert!(geometry.layout.compact_width && geometry.layout.compact_height);
    for workspace in [
        Workspace::Feed,
        Workspace::Discover,
        Workspace::History,
        Workspace::ReadingList,
        Workspace::Later,
        Workspace::Hidden,
    ] {
        let rail_height = match workspace {
            Workspace::History => geometry.history_rail_min_height,
            _ => geometry.rail_min_height,
        };
        assert!(geometry.feed_min_height + super::WORKSPACE_GAP + rail_height > 0.0);
    }
}

#[test]
fn keyboard_selection_and_detail_clear_are_stable_in_each_workspace() {
    for workspace in [
        Workspace::Feed,
        Workspace::Discover,
        Workspace::History,
        Workspace::ReadingList,
        Workspace::Later,
        Workspace::Hidden,
    ] {
        let mut state = State::default();
        state.refresh_fixture();
        match workspace {
            Workspace::Discover => State::discover_fixture_scene(&mut state),
            Workspace::History => {
                state.set_workspace(Workspace::History);
                history_fixture_scene(&mut state);
            }
            Workspace::ReadingList => State::reading_list_scene(&mut state),
            Workspace::Later => {
                let scope = state.reading_scope.clone();
                let item = state.feed_items.first().unwrap().clone();
                assert!(state.toggle_article_later_in_scope(&item, &scope));
                state.set_workspace(Workspace::Later);
            }
            Workspace::Hidden => State::hidden_scene(&mut state),
            _ => state.set_workspace(workspace),
        }
        state.selected_item = None;
        let mut tx = Tx::default();

        let expected_first_id = filtered_items_for_state(&state)
            .first()
            .map(|item| item.id.clone())
            .expect("workspace fixture must contain a first article");
        assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
        assert_eq!(
            state.selected_item.as_deref(),
            Some(expected_first_id.as_str())
        );
        assert!(on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));
        assert!(state.selected_item.is_none());
        assert!(!on_key(&mut state, &KeyEvent::from(Key::Enter), &mut tx));
    }
}

#[test]
fn keyboard_matrix_covers_default_edges_empty_results_and_safe_enter() {
    let mut state = State::default();
    assert!(state.selected_item.is_none());
    state.refresh_fixture();
    let first_id = state
        .feed_items
        .first()
        .map(|item| item.id.clone())
        .expect("fixture must contain a first article");
    let last_id = state
        .feed_items
        .last()
        .map(|item| item.id.clone())
        .expect("fixture must contain a last article");
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Up), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some(last_id.as_str()));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some(last_id.as_str()));

    state.selected_item = Some(first_id.clone());
    assert!(on_key(&mut state, &KeyEvent::from(Key::Up), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some(first_id.as_str()));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));
    assert!(state.selected_item.is_none());
    assert!(!on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));

    let mut empty = State::default();
    empty.refresh_fixture();
    empty.filter_text.text = "no matching article".to_owned();
    assert!(filtered_items_for_state(&empty).is_empty());
    assert!(on_key(&mut empty, &KeyEvent::from(Key::Down), &mut tx));
    assert!(empty.selected_item.is_none());
    assert!(on_key(&mut empty, &KeyEvent::from(Key::Up), &mut tx));
    assert!(empty.selected_item.is_none());
    assert!(!on_key(&mut empty, &KeyEvent::from(Key::Enter), &mut tx));

    let requests = tx.take_cold(|cold| &mut cold.open_urls);
    assert!(requests.is_empty(), "empty selection must not open a URL");
}

#[test]
fn keyboard_selection_requests_the_scoped_scroll_anchor() {
    let mut state = State::default();
    state.refresh_fixture();
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    let reveals = tx.reveals_asked();
    assert_eq!(reveals.len(), 1);
    assert_eq!(reveals[0].scope.as_deref(), Some("feed-items"));
    assert_eq!(reveals[0].key, "item-1");

    let mut next_tx = Tx::default();
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut next_tx));
    let next_reveals = next_tx.reveals_asked();
    assert_eq!(next_reveals.len(), 1);
    assert_eq!(next_reveals[0].scope.as_deref(), Some("feed-items"));
    assert_eq!(next_reveals[0].key, "item-2");

    let mut empty = State::default();
    empty.refresh_fixture();
    empty.filter_text.text = "no matching article".to_owned();
    let mut empty_tx = Tx::default();
    assert!(on_key(
        &mut empty,
        &KeyEvent::from(Key::Down),
        &mut empty_tx
    ));
    assert!(empty_tx.reveals_asked().is_empty());
}

#[test]
fn keyboard_enter_opens_only_the_selected_safe_url() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("1".to_owned());
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Enter), &mut tx));
    let requests = tx.take_cold(|cold| &mut cold.open_urls);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url,
        "https://example.test/articles/rust-offline"
    );

    state.feed_items[0].url = "javascript:alert(1)".to_owned();
    let mut unsafe_tx = Tx::default();
    assert!(on_key(
        &mut state,
        &KeyEvent::from(Key::Enter),
        &mut unsafe_tx,
    ));
    let unsafe_requests = unsafe_tx.take_cold(|cold| &mut cold.open_urls);
    assert!(unsafe_requests.is_empty(), "unsafe URL must be rejected");
}

#[test]
fn crawler_not_due_is_an_information_notice() {
    let state = State {
        status: FeedStatus::CrawlerNotDue {
            retry_after_millis: 120_000,
        },
        ..State::default()
    };
    assert_eq!(
        status_notice_label(&state),
        Some((
            "Info",
            "Retry after 120 s. Keeping the current articles.".to_owned()
        ))
    );
}

#[test]
fn status_notice_is_visible_for_loading_error_and_partial_states() {
    let status = |status| State {
        status,
        ..State::default()
    };

    assert_eq!(
        status_notice_label(&status(FeedStatus::RemoteLoading)).map(|(category, _)| category),
        Some("Loading")
    );
    assert_eq!(
        status_notice_label(&status(FeedStatus::RemoteError("offline".to_owned())))
            .map(|(category, _)| category),
        Some("Error")
    );
    assert_eq!(
        status_notice_label(&status(FeedStatus::Error("fixture failed".to_owned())))
            .map(|(category, _)| category),
        Some("Error")
    );
    assert_eq!(
        status_notice_label(&status(FeedStatus::RemoteDegraded(
            crate::remote_feed_result::RemoteDegradedState {
                items: Vec::new(),
                errors: Vec::new(),
                omitted_source_ids: vec!["source".to_owned()],
                selected_aliases: Default::default(),
                diagnostic_page: 0,
            },
        )))
        .map(|(category, _)| category),
        Some("Partial")
    );
    assert_eq!(
        status_notice_label(&status(FeedStatus::Stale)),
        Some(("Stale", "Stale cache · refresh recommended".to_owned()))
    );
    assert!(status_notice_label(&status(FeedStatus::RemoteRefreshed)).is_none());
}

#[test]
fn history_cache_freshness_is_visible_with_the_existing_status_notice() {
    let mut state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryError("offline".to_owned()),
        remote_base_url: TextEdit::new("https://fixture.test/".to_owned()),
        history_query: TextEdit::new("rust".to_owned()),
        history_cache_display: Some(HistoryCacheDisplay {
            base_url: "https://fixture.test".to_owned(),
            request: history_request("rust"),
            freshness: HistoryCacheFreshness::Saved,
        }),
        ..State::default()
    };
    let (_, message) = status_notice_label(&state).expect("History error remains announced");
    assert!(message.contains("Remote history error: offline"));
    assert!(message.contains("Showing saved history"));

    state.history_query.text = "cargo".to_owned();
    state
        .history_cache_display
        .as_mut()
        .expect("display")
        .freshness = HistoryCacheFreshness::Stale;
    assert!(status_message(&state).contains("Showing previous stale history"));

    state.status = FeedStatus::HistoryLoading;
    assert_eq!(
        status_notice_label(&state).map(|(category, _)| category),
        Some("Loading")
    );
    state.status = FeedStatus::HistoryEventLoading;
    let (category, message) = status_notice_label(&state).expect("event loading notice");
    assert_eq!(category, "Loading");
    assert!(message.contains("Showing previous stale history"));
    state.status = FeedStatus::HistoryEventError("offline".to_owned());
    let (category, message) = status_notice_label(&state).expect("event error notice");
    assert_eq!(category, "Error");
    assert!(message.contains("Showing previous stale history"));
    state.status = FeedStatus::HistoryEventRefreshed;
    let (category, message) = status_notice_label(&state).expect("saved status persists");
    assert_eq!(category, "Info");
    assert!(message.contains("Showing previous stale history"));
}

#[test]
fn history_search_row_projection_uses_one_partial_status_notice() {
    let state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryPartial { dropped_rows: 2 },
        ..State::default()
    };

    assert_eq!(
        status_notice_label(&state),
        Some((
            "Partial",
            "Remote history search skipped 2 invalid article row(s).".to_owned(),
        ))
    );
}

#[test]
fn stale_fixture_keeps_cached_feed_and_requests_refresh() {
    let mut state = State::default();
    State::stale_fixture_scene(&mut state);

    assert_eq!(state.status, FeedStatus::Stale);
    assert_eq!(state.status.label(), "Stale cache · refresh recommended");
    assert!(!state.refreshed);
    assert_eq!(state.feed_items.len(), 4);
    assert_eq!(state.selected_source, crate::feed::ALL_SOURCES);
    assert_eq!(
        status_notice_label(&state).map(|(category, _)| category),
        Some("Stale")
    );
}

#[test]
fn offline_fixture_and_local_refresh_are_not_remote_statuses() {
    let mut state = State::default();

    assert_eq!(state.status, FeedStatus::Idle);
    assert_eq!(
        state.status.label(),
        "Offline fixture · no server connected"
    );
    assert!(status_notice_label(&state).is_none());

    state.refresh_fixture();

    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.status.label(), "Local fixture refreshed.");
    assert!(status_notice_label(&state).is_none());
}

#[test]
fn degraded_and_error_results_keep_old_feed_but_legal_empty_is_fresh_empty() {
    let previous = crate::feed::load_fixture_items()
        .expect("the local fixture should decode")
        .into_iter()
        .take(1)
        .collect::<Vec<_>>();
    let mut state = State {
        feed_items: previous.clone(),
        ..State::default()
    };
    let degraded = RemoteDegradedState {
        items: previous.clone(),
        errors: vec![RemoteErrorDetail {
            code: Some("SOURCE_ERROR".to_owned()),
            source_id: Some("hackernews".to_owned()),
            message: "temporary failure".to_owned(),
        }],
        omitted_source_ids: Vec::new(),
        selected_aliases: Default::default(),
        diagnostic_page: 0,
    };

    state.apply_remote_result(Ok(RemoteFeedResult::Degraded(degraded)));
    assert_eq!(state.feed_items, previous);
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    assert!(state.status.label().contains("previous Feed retained"));
    assert_eq!(
        status_notice_label(&state).map(|(category, _)| category),
        Some("Partial")
    );

    state.apply_remote_result(Err("offline".to_owned()));
    assert_eq!(state.feed_items, previous);
    assert_eq!(state.status, FeedStatus::RemoteError("offline".to_owned()));
    assert_eq!(
        status_notice_label(&state).map(|(category, _)| category),
        Some("Error")
    );

    state.apply_remote_result(Ok(RemoteFeedResult::Complete(Vec::new())));
    assert!(state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(status_notice_label(&state).is_none());
}

#[test]
fn empty_feed_states_explain_offline_empty_result_filters_and_failures() {
    let mut state = State::default();
    assert_eq!(
        empty_state_label(&state),
        Some("No articles yet. Refresh to load sample articles or connect to a service.")
    );

    state.status = FeedStatus::Refreshed;
    assert_eq!(
        empty_state_label(&state),
        Some("No articles are available in the local feed.")
    );

    state.status = FeedStatus::RemoteRefreshed;
    assert_eq!(
        empty_state_label(&state),
        Some("The last refresh loaded no articles. Refresh to load the current selection.")
    );

    state.status = FeedStatus::RemoteNoSources;
    assert_eq!(
        empty_state_label(&state),
        Some(
            "No enabled sources are available for this service. Discover sources again after the service enables a source."
        )
    );

    state.status = FeedStatus::RemoteLoading;
    assert_eq!(empty_state_label(&state), None);

    state.status = FeedStatus::RemoteError("offline".to_owned());
    assert_eq!(
        empty_state_label(&state),
        Some("No earlier articles are available while the service request is failing.")
    );
    assert_eq!(
        status_notice_label(&state)
            .map(|(_, message)| message)
            .as_deref(),
        Some("Remote error: offline")
    );

    state.status = FeedStatus::RemoteDegraded(RemoteDegradedState {
        items: Vec::new(),
        errors: Vec::new(),
        omitted_source_ids: vec!["source".to_owned()],
        selected_aliases: Default::default(),
        diagnostic_page: 0,
    });
    assert_eq!(
        empty_state_label(&state),
        Some("The service returned a partial response. No earlier articles are available.")
    );
    assert!(
        status_notice_label(&state)
            .expect("partial result notice")
            .1
            .contains("no previous Feed was available")
    );

    state.status = FeedStatus::Stale;
    assert_eq!(
        empty_state_label(&state),
        Some("No cached articles are available. Refresh the service to load articles.")
    );

    state.refresh_fixture();
    state.filter_text.text = "does not match".to_owned();
    state.selected_source = "hackernews".to_owned();
    assert_eq!(
        empty_state_label(&state),
        Some("No articles match this source and search.")
    );
}

#[test]
fn switching_source_after_a_successful_empty_response_prompts_refresh() {
    let mut state = State {
        status: FeedStatus::RemoteRefreshed,
        selected_source: "source-a".into(),
        ..State::default()
    };
    let message = empty_state_label(&state);
    assert_eq!(
        message,
        Some("The last refresh loaded no articles. Refresh to load the current selection.")
    );
    state.select_source("source-z");
    assert_eq!(empty_state_label(&state), message);
}
