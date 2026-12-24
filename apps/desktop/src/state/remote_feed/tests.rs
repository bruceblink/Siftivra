use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use super::State;
use crate::feed::FeedStatus;
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::reading_scope::endpoint_reading_scope;

fn item(id: &str, title: &str) -> FeedItem {
    FeedItem::new(
        id,
        title,
        format!("https://example.test/{id}"),
        "2026-12-20T03:00:00Z",
        "hackernews",
    )
}

#[test]
fn stale_complete_feed_commits_its_endpoint_reading_scope() {
    let mut state = State::default();
    assert!(state.set_reading_status("shared-article", ReadingStatus::Saved));

    state.apply_remote_result_in_reading_scope(
        Ok(RemoteFeedResult::Stale(vec![item(
            "shared-article",
            "Stale endpoint article",
        )])),
        endpoint_reading_scope("https://endpoint.example"),
        "https://endpoint.example",
    );

    assert_eq!(state.status, FeedStatus::Stale);
    assert_eq!(state.feed_items[0].title, "Stale endpoint article");
    assert_eq!(
        state.reading_status("shared-article"),
        ReadingStatus::Unread
    );
}

#[test]
fn partial_or_failed_feed_keeps_the_previous_reading_scope() {
    let mut state = State::default();
    state.use_endpoint_reading_scope("https://first.example");
    state.feed_items = vec![item("shared-article", "First endpoint article")];
    assert!(state.set_reading_status("shared-article", ReadingStatus::Saved));
    let partial = RemoteFeedResult::from_parts(
        true,
        false,
        vec![],
        vec![item("partial-article", "Partial article")],
        vec![],
    );
    let expected_partial = match &partial {
        RemoteFeedResult::Degraded(degraded) => degraded.clone(),
        _ => unreachable!("partial source data is degraded"),
    };

    state.apply_remote_result_in_reading_scope(
        Ok(partial),
        endpoint_reading_scope("https://second.example"),
        "https://second.example",
    );
    assert_eq!(state.status, FeedStatus::RemoteDegraded(expected_partial));
    assert_eq!(state.feed_items[0].title, "First endpoint article");
    assert_eq!(state.reading_status("shared-article"), ReadingStatus::Saved);

    state.apply_remote_result_in_reading_scope(
        Err("service unavailable".to_owned()),
        endpoint_reading_scope("https://second.example"),
        "https://second.example",
    );
    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
    assert_eq!(state.reading_status("shared-article"), ReadingStatus::Saved);
}
