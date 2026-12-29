//! Source update metadata from a validated LatestNews response.

use serde_json::Value;
use siftivra_contract::{SourceStatus, history::MAX_ARTICLE_MILLISECONDS, normalize_history_since};
use siftivra_core::vnext::feed::{FeedSourceStatus, FeedSourceUpdate};

/// Interpret a numeric service timestamp directly as milliseconds. Invalid
/// values remain unknown; a small number is never converted from seconds.
pub(super) fn numeric_milliseconds(milliseconds: f64) -> Option<u64> {
    (milliseconds.is_finite()
        && milliseconds.fract() == 0.0
        && (1.0..=MAX_ARTICLE_MILLISECONDS as f64).contains(&milliseconds))
    .then_some(milliseconds as u64)
}

/// LatestNews sends numeric update times in milliseconds. Text dates use the
/// existing date parser. Ambiguous numeric strings do not establish a time.
pub(super) fn source_update(status: SourceStatus, updated: &Value) -> Option<FeedSourceUpdate> {
    let status = match status {
        SourceStatus::Success => FeedSourceStatus::Fetched,
        SourceStatus::Cache => FeedSourceStatus::Cached,
        SourceStatus::Empty => FeedSourceStatus::Empty,
        SourceStatus::DegradedCache | SourceStatus::StaleCache => return None,
    };
    let updated_at_ms = match updated {
        Value::Number(number) => number.as_f64().and_then(numeric_milliseconds),
        Value::String(text) if text.trim().parse::<f64>().is_err() => {
            normalize_history_since(updated).and_then(|value| value.as_u64())
        }
        _ => None,
    };
    Some(FeedSourceUpdate {
        status,
        updated_at_ms,
    })
}

#[cfg(test)]
mod tests;
