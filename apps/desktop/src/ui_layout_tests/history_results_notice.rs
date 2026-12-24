use std::thread;
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use super::{empty_state_label, status_message, status_notice_label};
use crate::feed::{FeedStatus, HistorySearchResult};
use crate::state::{State, Workspace};

#[test]
fn history_toolbar_reports_only_the_displayed_results_search_mode() {
    let mut state = state_with_live_result(true);
    assert!(!super::super::filter_status(&state, 0).contains("search mode"));
    state.history_search_mode = Some(siftivra_contract::ArticleSearchMode::Like);
    state.history_query.text = "cargo".into();
    assert!(super::super::filter_status(&state, 0).contains("Results search mode: LIKE"));
    state.set_workspace(Workspace::Feed);
    assert!(!super::super::filter_status(&state, 0).contains("search mode"));
}

fn state_with_live_result(empty: bool) -> State {
    let mut state = State {
        workspace: Workspace::History,
        remote_base_url: TextEdit::new("https://fixture.test".to_owned()),
        history_query: TextEdit::new("rust".to_owned()),
        ..State::default()
    };
    let items = if empty {
        vec![]
    } else {
        vec![FeedItem::new(
            "article-1",
            "A Rust article",
            "https://example.test/article",
            "2026-12-20T03:00:00Z",
            "source-1",
        )]
    };
    state.apply_history_result(
        "https://fixture.test".to_owned(),
        "rust".to_owned(),
        Ok(HistorySearchResult::session_only(items)),
    );
    state
}

#[test]
fn edited_history_inputs_identify_previous_live_results_including_empty_results() {
    for empty in [false, true] {
        let mut state = state_with_live_result(empty);
        assert!(status_notice_label(&state).is_none());

        state.history_query.text = "cargo".to_owned();
        let (category, message) = status_notice_label(&state).expect("previous results notice");
        assert_eq!(category, "Info");
        assert!(message.contains("Showing previous history results"));
        assert!(!message.contains("rust") && !message.contains("cargo"));
        assert_eq!(state.feed_items.is_empty(), empty);

        state.history_query.text = "rust".to_owned();
        state.remote_base_url.text = "https://other.test".to_owned();
        assert!(status_message(&state).contains("Showing previous history results"));
        assert!(!status_message(&state).contains("other.test"));
    }
}

#[test]
fn empty_history_describes_the_search_that_returned_it() {
    let mut state = state_with_live_result(true);
    assert_eq!(
        empty_state_label(&state),
        Some("No articles matched the history query.")
    );
    state.history_query.text = "cargo".to_owned();
    assert_eq!(
        empty_state_label(&state),
        Some("The previous history search returned no articles.")
    );
    state.apply_history_result(
        "https://fixture.test".to_owned(),
        "cargo".to_owned(),
        Ok(HistorySearchResult::session_only(vec![])),
    );
    assert_eq!(
        empty_state_label(&state),
        Some("No articles matched the history query.")
    );
    assert!(status_notice_label(&state).is_none());
}

#[test]
fn failed_or_loading_search_keeps_live_results_marked_until_a_success() {
    let mut state = state_with_live_result(false);
    state.begin_history_refresh_with("rust", |_, _| Err("offline".to_owned()));
    assert!(status_message(&state).contains("Showing previous history results"));
    for _ in 0..200 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let (category, message) = status_notice_label(&state).expect("error notice");
    assert_eq!(category, "Error");
    assert!(message.contains("offline"));
    assert!(message.contains("Showing previous history results"));
    assert_eq!(state.feed_items.len(), 1);

    state.status = FeedStatus::HistoryEventRefreshed;
    assert!(status_message(&state).contains("Showing previous history results"));
    state.history_query.text = "cargo".to_owned();
    state.apply_history_result(
        "https://fixture.test".to_owned(),
        "cargo".to_owned(),
        Ok(HistorySearchResult::session_only(vec![])),
    );
    assert!(state.feed_items.is_empty());
    assert!(status_notice_label(&state).is_none());
    assert!(!status_message(&state).contains("previous"));
}

#[test]
fn partial_success_replaces_previous_results_and_retains_partial_notice() {
    let mut state = state_with_live_result(false);
    state.history_query.text = "cargo".to_owned();
    state.begin_history_refresh_with_snapshot("cargo", |_, _| {
        let mut result = HistorySearchResult::session_only(vec![]);
        result.dropped_rows = 2;
        Ok(result)
    });
    for _ in 0..200 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.status, FeedStatus::HistoryPartial { dropped_rows: 2 });
    assert!(state.feed_items.is_empty());
    let (category, message) = status_notice_label(&state).expect("partial notice");
    assert_eq!(category, "Partial");
    assert!(!message.contains("previous"));

    state.remote_base_url.text = "https://fixture.test/".to_owned();
    assert!(state.history_result_notice().is_none());
    state.remote_base_url.text = "https://other.test".to_owned();
    assert!(status_message(&state).contains("Showing previous history results"));
}
