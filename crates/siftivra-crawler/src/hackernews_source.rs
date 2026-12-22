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

/// The official public Hacker News API base URL.
pub const HACKERNEWS_API_BASE_URL: &str = "https://hacker-news.firebaseio.com/v0";
/// Stable source identity shared by the two steps of the official API.
pub const HACKERNEWS_SOURCE_ID: &str = "hackernews";
/// Endpoint identity for the ordered story ID response.
pub const HACKERNEWS_TOPSTORIES_ENDPOINT_ID: &str = "topstories";
/// Endpoint identity for one story metadata response.
pub const HACKERNEWS_ITEM_ENDPOINT_ID: &str = "item";

/// Parser version for the official topstories ID-list shape.
pub const HACKERNEWS_STORY_IDS_PARSER_VERSION: &str = "hackernews-topstories-v1";

/// One official Hacker News request endpoint.
///
/// `TopStories` and `Item` have separate parser identities. Keeping the item
/// ID numeric prevents a caller from injecting a path, query, or authority
/// into the generated URL.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HackerNewsEndpoint {
    TopStories,
    Item { id: u64 },
}

impl HackerNewsEndpoint {
    /// Creates one item endpoint from a positive official story ID.
    pub fn item(id: u64) -> Result<Self, CrawlError> {
        if id == 0 {
            return Err(CrawlError::InvalidItem {
                item_index: 0,
                message: "Hacker News item ID must be a positive integer".to_owned(),
            });
        }
        Ok(Self::Item { id })
    }

    pub const fn source_id(self) -> &'static str {
        HACKERNEWS_SOURCE_ID
    }

    pub const fn endpoint_id(self) -> &'static str {
        match self {
            Self::TopStories => HACKERNEWS_TOPSTORIES_ENDPOINT_ID,
            Self::Item { .. } => HACKERNEWS_ITEM_ENDPOINT_ID,
        }
    }

    pub const fn parser_version(self) -> &'static str {
        match self {
            Self::TopStories => HACKERNEWS_STORY_IDS_PARSER_VERSION,
            Self::Item { .. } => crate::HACKERNEWS_PARSER_VERSION,
        }
    }

    /// Builds the fixed official HTTPS URL for this endpoint.
    pub fn url(self) -> String {
        match self {
            Self::TopStories => format!("{HACKERNEWS_API_BASE_URL}/topstories.json"),
            Self::Item { id } => format!("{HACKERNEWS_API_BASE_URL}/item/{id}.json"),
        }
    }
}

/// A bounded, ordered request plan for the official two-step API.
///
/// The plan only describes requests. It does not perform I/O, retry, schedule
/// or approve a source. `item_endpoints` follows the first occurrence order
/// from [`HackerNewsStoryIds`], while duplicate diagnostics are retained.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HackerNewsRequestPlan {
    pub topstories: HackerNewsEndpoint,
    pub item_endpoints: Vec<HackerNewsEndpoint>,
    pub diagnostics: Vec<CrawlDiagnostic>,
}

impl HackerNewsRequestPlan {
    pub fn from_story_ids(
        story_ids: &HackerNewsStoryIds,
        max_items: usize,
    ) -> Result<Self, CrawlError> {
        if story_ids.parser_version != HACKERNEWS_STORY_IDS_PARSER_VERSION {
            return Err(CrawlError::InvalidItem {
                item_index: 0,
                message: "Hacker News story ID parser version is unsupported".to_owned(),
            });
        }
        if story_ids.ids.len() > max_items {
            return Err(CrawlError::ItemLimitExceeded { max: max_items });
        }

        let mut item_endpoints = Vec::with_capacity(story_ids.ids.len());
        for (item_index, id) in story_ids.ids.iter().copied().enumerate() {
            item_endpoints.push(HackerNewsEndpoint::item(id).map_err(|error| match error {
                CrawlError::InvalidItem { message, .. } => CrawlError::InvalidItem {
                    item_index,
                    message,
                },
                other => other,
            })?);
        }
        Ok(Self {
            topstories: HackerNewsEndpoint::TopStories,
            item_endpoints,
            diagnostics: story_ids.diagnostics.clone(),
        })
    }
}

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
