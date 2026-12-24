use siftivra_contract::ArticleSearchMode;

use super::{HISTORY_SEARCH_JSON, history_request, history_result_from_payload};
use crate::state::{State, Workspace};

fn payload(mode: &str, empty: bool) -> Vec<u8> {
    let mut body: serde_json::Value = serde_json::from_slice(HISTORY_SEARCH_JSON).unwrap();
    body["data"]["searchMode"] = mode.into();
    if empty {
        body["data"]["items"] = serde_json::json!([]);
        body["meta"]["itemCount"] = 0.into();
    }
    serde_json::to_vec(&body).unwrap()
}

#[test]
fn live_and_cached_history_preserve_actual_search_mode_even_for_empty_results() {
    for (wire, mode) in [
        ("fts", ArticleSearchMode::Fts),
        ("like", ArticleSearchMode::Like),
    ] {
        let bytes = payload(wire, true);
        let (url, worker) = super::start_history_fixture_with_response(bytes.clone());
        let live = crate::feed::load_remote_history_snapshot(&url, "rust").unwrap();
        worker.join().unwrap();
        assert_eq!(live.search_mode, Some(mode));
        assert!(live.items.is_empty());
        let cached = history_result_from_payload(&history_request("rust"), &bytes).unwrap();
        assert_eq!(cached.search_mode, Some(mode));
        let mut state = State {
            workspace: Workspace::History,
            ..State::default()
        };
        state.remote_base_url.text = url.clone();
        state.history_query.text = "rust".into();
        state.apply_history_result(url, "rust".into(), Ok(live));
        assert_eq!(state.history_search_mode, Some(mode));
        assert!(
            state
                .history_search_mode_label()
                .unwrap()
                .contains(&wire.to_uppercase())
        );
    }
}

#[test]
fn unavailable_is_an_error_and_never_a_successful_empty_cache() {
    let mut body: serde_json::Value =
        serde_json::from_slice(&payload("unavailable", true)).unwrap();
    body["data"]["status"] = "unavailable".into();
    let bytes = serde_json::to_vec(&body).unwrap();
    let (url, worker) = super::start_history_fixture_with_response(bytes.clone());
    let error = crate::feed::load_remote_history_snapshot(&url, "rust")
        .err()
        .unwrap();
    worker.join().unwrap();
    assert!(error.contains("unavailable"));
    assert!(error.contains("search mode: unavailable"));
    assert!(history_result_from_payload(&history_request("rust"), &bytes).is_err());
}

#[test]
fn mode_follows_displayed_rows_across_failed_and_isolated_requests() {
    let mut state = State {
        workspace: Workspace::History,
        ..State::default()
    };
    state.remote_base_url.text = "https://first.test".into();
    state.history_query.text = "rust".into();
    let result =
        history_result_from_payload(&history_request("rust"), &payload("fts", false)).unwrap();
    state.apply_history_result("https://first.test".into(), "rust".into(), Ok(result));
    assert_eq!(state.history_search_mode, Some(ArticleSearchMode::Fts));

    state.remote_base_url.text = "https://second.test".into();
    state.begin_history_refresh_with("cargo", |_, _| Err("offline".into()));
    let ticket = state.history_cache_attempt.as_ref().unwrap().ticket;
    let cached = || {
        history_result_from_payload(&history_request("cargo"), &{
            let mut body: serde_json::Value =
                serde_json::from_slice(&payload("like", true)).unwrap();
            body["data"]["query"] = "cargo".into();
            serde_json::to_vec(&body).unwrap()
        })
        .unwrap()
    };
    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://first.test".into(),
        history_request("cargo"),
        1_800_000_000_000,
        cached(),
        1_800_000_000_001,
    ));
    assert!(!state.apply_cached_history_snapshot(
        ticket,
        "https://second.test".into(),
        history_request("rust"),
        1_800_000_000_000,
        cached(),
        1_800_000_000_001,
    ));
    assert_eq!(state.history_search_mode, Some(ArticleSearchMode::Fts));
    assert!(state.apply_cached_history_snapshot(
        ticket,
        "https://second.test".into(),
        history_request("cargo"),
        1_800_000_000_000,
        cached(),
        1_800_000_000_001,
    ));
    assert_eq!(state.history_search_mode, Some(ArticleSearchMode::Like));
    assert!(state.feed_items.is_empty());
    state.clear_history_results();
    assert_eq!(state.history_search_mode, None);
}
