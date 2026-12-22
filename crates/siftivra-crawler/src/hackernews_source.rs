//! Pure helpers for the two-step official Hacker News API shape.
//!
//! The official `topstories.json` endpoint returns story IDs. Each ID then
//! needs a bounded `item/<id>.json` request. This module only validates and
//! combines already received values; transport, scheduling, retries and
//! authorization remain separate concerns.

use std::collections::BTreeSet;

use serde_json::{Value, from_slice, to_vec};

use crate::hackernews::check_json_depth;
use crate::{CrawlBatch, CrawlDiagnostic, CrawlError, CrawlLimits, parse_hackernews};

/// Parser version for the official topstories ID-list shape.
pub const HACKERNEWS_STORY_IDS_PARSER_VERSION: &str = "hackernews-topstories-v1";

/// A bounded, ordered topstories result. Duplicate IDs are removed after the
/// first occurrence and retained as non-fatal diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub struct HackerNewsStoryIds {
    pub ids: Vec<u64>,
    pub diagnostics: Vec<CrawlDiagnostic>,
    pub parser_version: &'static str,
}

/// Parses the official `topstories.json` array without performing I/O.
pub fn parse_hackernews_story_ids(
    input: &[u8],
    limits: CrawlLimits,
) -> Result<HackerNewsStoryIds, CrawlError> {
    if input.len() > limits.max_bytes {
        return Err(CrawlError::InputTooLarge {
            actual: input.len(),
            max: limits.max_bytes,
        });
    }
    let root: Value =
        from_slice(input).map_err(|error| CrawlError::MalformedJson(error.to_string()))?;
    check_json_depth(&root, limits.max_depth)?;
    let Value::Array(values) = root else {
        return Err(CrawlError::MalformedJson(
            "topstories root must be an array".to_owned(),
        ));
    };
    if values.len() > limits.max_items {
        return Err(CrawlError::ItemLimitExceeded {
            max: limits.max_items,
        });
    }

    let mut ids = Vec::with_capacity(values.len());
    let mut seen = BTreeSet::new();
    let mut diagnostics = Vec::new();
    for (item_index, value) in values.into_iter().enumerate() {
        let Some(id) = value.as_u64().filter(|id| *id > 0) else {
            return Err(CrawlError::InvalidItem {
                item_index,
                message: "topstories ID must be a positive integer".to_owned(),
            });
        };
        if seen.insert(id) {
            ids.push(id);
        } else {
            diagnostics.push(CrawlDiagnostic::Duplicate {
                item_index,
                canonical_key: id.to_string(),
            });
        }
    }
    Ok(HackerNewsStoryIds {
        ids,
        diagnostics,
        parser_version: HACKERNEWS_STORY_IDS_PARSER_VERSION,
    })
}

/// Combines bounded individual item responses and parses their story
/// metadata in the original response order. Each response must be a JSON
/// object, array of item objects, or JSON `null` empty response.
pub fn parse_hackernews_item_responses(
    source_id: &str,
    responses: &[&[u8]],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    let total_bytes = responses
        .iter()
        .try_fold(0_usize, |total, response| total.checked_add(response.len()))
        .ok_or(CrawlError::InputTooLarge {
            actual: usize::MAX,
            max: limits.max_bytes,
        })?;
    if total_bytes > limits.max_bytes {
        return Err(CrawlError::InputTooLarge {
            actual: total_bytes,
            max: limits.max_bytes,
        });
    }
    if responses.len() > limits.max_items {
        return Err(CrawlError::ItemLimitExceeded {
            max: limits.max_items,
        });
    }

    let mut values = Vec::new();
    for response in responses {
        let value: Value =
            from_slice(response).map_err(|error| CrawlError::MalformedJson(error.to_string()))?;
        check_json_depth(&value, limits.max_depth)?;
        match value {
            Value::Object(_) => values.push(value),
            Value::Array(items) => {
                if values.len().saturating_add(items.len()) > limits.max_items {
                    return Err(CrawlError::ItemLimitExceeded {
                        max: limits.max_items,
                    });
                }
                values.extend(items);
            }
            Value::Null => {}
            _ => {
                return Err(CrawlError::MalformedJson(
                    "Hacker News item response must be an object or array".to_owned(),
                ));
            }
        }
    }
    let combined = to_vec(&values).map_err(|error| CrawlError::MalformedJson(error.to_string()))?;
    if combined.len() > limits.max_bytes {
        return Err(CrawlError::InputTooLarge {
            actual: combined.len(),
            max: limits.max_bytes,
        });
    }
    parse_hackernews(source_id, &combined, limits)
}
