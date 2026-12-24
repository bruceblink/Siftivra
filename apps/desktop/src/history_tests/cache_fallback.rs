use std::thread;
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::cache::CachePolicy;
use siftivra_core::feed::FeedItem;

use crate::feed::{FeedStatus, HistorySearchResult};
use crate::history_state::HistoryCacheFreshness;
use crate::state::{State, Workspace};

fn cached_result(id: &str) -> HistorySearchResult {
    HistorySearchResult::session_only(vec![FeedItem::new(
        id,
        format!("History cache {id}"),
        format!("https://example.test/{id}"),
        "2026-12-20T03:00:00Z",
        "history-source",
    )])
}

fn fail_remote_history(state: &mut State, endpoint: &str, query: &str) {
    state.remote_base_url = TextEdit::new(endpoint.to_owned());
    state.begin_history_refresh_with(query, |_, _| Err("mock request failed".to_owned()));
    for _ in 0..200 {
        if state.poll_remote() {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("History network request did not settle");
}

fn current_cache_ticket(state: &State) -> siftivra_core::refresh::Ticket {
    state
        .history_cache_attempt
        .as_ref()
        .expect("active History cache request")
        .ticket
}

fn displayed_freshness(state: &State) -> Option<HistoryCacheFreshness> {
    state
        .history_cache_display
        .as_ref()
        .map(|display| display.freshness)
}

#[test]
fn history_cache_freshness_uses_the_existing_seven_day_and_future_limits() {
    let policy = CachePolicy::default();
    let now_ms = 1_800_000_000_000_i64;
    let freshness =
        |fetched_at_ms| crate::history_state::classify_history_cache(fetched_at_ms, now_ms);

    assert_eq!(
        freshness(now_ms - policy.fresh_for_ms() as i64),
        Some(HistoryCacheFreshness::Saved)
    );
    assert_eq!(
        freshness(now_ms - policy.fresh_for_ms() as i64 - 1),
        Some(HistoryCacheFreshness::Stale)
    );
    assert_eq!(
        freshness(now_ms + policy.future_skew_ms() as i64),
        Some(HistoryCacheFreshness::Saved)
    );
    assert_eq!(freshness(now_ms + policy.future_skew_ms() as i64 + 1), None);
    assert_eq!(freshness(1), Some(HistoryCacheFreshness::Stale));
    assert_eq!(freshness(-1), None);
}

#[test]
fn matching_cached_history_remains_visible_when_network_fails_first() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test/", "rust");
    assert_eq!(
        state.status,
        FeedStatus::HistoryError("mock request failed".to_owned())
    );
    let ticket = current_cache_ticket(&state);

    assert!(state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("cached-after-error"),
        1_800_000_000_001,
    ));
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));
    assert_eq!(state.feed_items[0].id, "cached-after-error");
    assert_eq!(
        displayed_freshness(&state),
        Some(HistoryCacheFreshness::Saved)
    );
    assert_eq!(
        state.status,
        FeedStatus::HistoryError("mock request failed".to_owned())
    );
}

#[test]
fn clock_rollback_rejects_future_cache_without_replacing_previous_history() {
    let previous_item = FeedItem::new(
        "previous-history",
        "Previous History result",
        "https://example.test/previous-history",
        "2026-12-20T02:00:00Z",
        "history-source",
    );
    let mut state = State {
        workspace: Workspace::History,
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);

    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("future-cache-after-clock-rollback"),
        1_799_913_600_000,
    ));
    assert_eq!(state.feed_items, vec![previous_item]);
    assert_eq!(
        state.status,
        FeedStatus::HistoryError("mock request failed".to_owned())
    );
    assert_eq!(displayed_freshness(&state), None);
}

#[test]
fn same_scope_resubmission_rejects_the_previous_cache_ticket() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let old_ticket = current_cache_ticket(&state);
    fail_remote_history(&mut state, "https://fixture.test/", "rust");
    let new_ticket = current_cache_ticket(&state);
    assert_ne!(old_ticket, new_ticket);

    assert!(!state.apply_cached_history_snapshot(
        old_ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("late-old-query"),
        1_800_000_000_001,
    ));
    assert!(state.feed_items.is_empty());
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));
}

#[test]
fn cache_for_an_edited_query_or_changed_endpoint_is_discarded() {
    for (endpoint, query, change_endpoint, change_query) in [
        ("https://fixture.test", "rust", true, false),
        ("https://fixture.test", "rust", false, true),
    ] {
        let mut state = State {
            workspace: Workspace::History,
            ..State::default()
        };
        fail_remote_history(&mut state, endpoint, query);
        let ticket = current_cache_ticket(&state);
        if change_endpoint {
            state.remote_base_url = TextEdit::new("https://different.test".to_owned());
        }
        if change_query {
            state.history_query = TextEdit::new("cargo".to_owned());
        }
        assert!(!state.apply_cached_history_snapshot(
            ticket,
            endpoint.to_owned(),
            crate::feed::history_request(query),
            1_800_000_000_000,
            cached_result("wrong-scope"),
            1_800_000_000_001,
        ));
        assert!(state.feed_items.is_empty());
    }
}

#[test]
fn cancelled_history_scope_discards_its_pending_cache() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);
    state.cancel_remote_refresh();
    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("after-cancel"),
        1_800_000_000_001,
    ));
    assert!(state.feed_items.is_empty());
}

#[test]
fn leaving_history_discards_its_pending_cache() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);
    state.set_workspace(Workspace::Feed);

    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("after-workspace-switch"),
        1_800_000_000_001,
    ));
    assert!(state.feed_items.is_empty());
    assert!(state.history_cache_attempt.is_none());
}

#[test]
fn rejected_network_scope_cannot_reactivate_a_late_cache() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);
    state.history_query = TextEdit::new("cargo".to_owned());
    state.apply_history_request_result(
        ticket,
        "https://fixture.test".to_owned(),
        "rust".to_owned(),
        Err("mock request failed".to_owned()),
    );
    state.history_query = TextEdit::new("rust".to_owned());

    assert!(state.history_cache_attempt.is_none());
    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("late-after-scope-error"),
        1_800_000_000_001,
    ));
    assert!(state.feed_items.is_empty());
}

#[test]
fn successful_empty_network_result_replaces_cached_history_and_its_label() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);
    assert!(state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("cached-history"),
        1_800_000_000_001,
    ));

    state.apply_history_result(
        "https://fixture.test".to_owned(),
        "rust".to_owned(),
        Ok(HistorySearchResult::session_only(Vec::new())),
    );
    assert!(state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(displayed_freshness(&state), None);
}

#[test]
fn cache_that_arrives_after_successful_empty_network_result_is_rejected() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);
    state.apply_history_request_result(
        ticket,
        "https://fixture.test".to_owned(),
        "rust".to_owned(),
        Ok(HistorySearchResult::session_only(Vec::new())),
    );

    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert!(state.feed_items.is_empty());
    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("late-cache"),
        1_800_000_000_001,
    ));
    assert!(state.feed_items.is_empty());
    assert_eq!(displayed_freshness(&state), None);
}

#[test]
fn late_cache_is_rejected_after_successful_network_result() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    fail_remote_history(&mut state, "https://fixture.test", "rust");
    let ticket = current_cache_ticket(&state);
    state.apply_history_request_result(
        ticket,
        "https://fixture.test".to_owned(),
        "rust".to_owned(),
        Ok(cached_result("fresh-network-result")),
    );

    assert_eq!(state.feed_items[0].id, "fresh-network-result");
    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://fixture.test".to_owned(),
        crate::feed::history_request("rust"),
        1_800_000_000_000,
        cached_result("late-cache"),
        1_800_000_000_001,
    ));
    assert_eq!(state.feed_items[0].id, "fresh-network-result");
    assert_eq!(displayed_freshness(&state), None);
}
