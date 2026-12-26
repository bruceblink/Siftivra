use serde_json::json;
use siftivra_contract::SourceStatus;
use siftivra_contract::history::MAX_ARTICLE_MILLISECONDS;
use siftivra_core::vnext::feed::{FeedSourceStatus, FeedSourceUpdate};

use super::source_update;

#[test]
fn source_statuses_and_numeric_milliseconds_are_preserved() {
    for (wire, status) in [
        (SourceStatus::Success, FeedSourceStatus::Fetched),
        (SourceStatus::Cache, FeedSourceStatus::Cached),
        (SourceStatus::Empty, FeedSourceStatus::Empty),
    ] {
        for milliseconds in [1, 1_797_000_000_000, MAX_ARTICLE_MILLISECONDS] {
            assert_eq!(
                source_update(wire, &json!(milliseconds)),
                Some(FeedSourceUpdate {
                    status,
                    updated_at_ms: Some(milliseconds),
                })
            );
        }
    }
    for status in [SourceStatus::StaleCache, SourceStatus::DegradedCache] {
        assert_eq!(source_update(status, &json!(1_797_000_000_000_u64)), None);
    }
}

#[test]
fn text_dates_are_normalized_without_guessing_numeric_strings() {
    let date = source_update(SourceStatus::Cache, &json!("2026-01-01T00:00:00Z")).unwrap();
    assert_eq!(date.updated_at_ms, Some(1_767_225_600_000));
    for value in [
        json!("1797000000000"),
        json!("123"),
        json!("not a date"),
        json!(0),
        json!(-1),
        json!(1.5),
        json!(MAX_ARTICLE_MILLISECONDS + 1),
        json!(null),
    ] {
        assert_eq!(
            source_update(SourceStatus::Success, &value)
                .unwrap()
                .updated_at_ms,
            None
        );
    }
}
