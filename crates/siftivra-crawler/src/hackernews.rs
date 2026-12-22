use std::collections::BTreeSet;

use serde::Deserialize;
use serde_json::{Value, from_slice};
use siftivra_contract::NewsItem;

use crate::url::canonical_url;
use crate::{
    CrawlBatch, CrawlDiagnostic, CrawlError, CrawlHealth, CrawlLimits, CrawlStatus, CrawledArticle,
    FeedFormat, HACKERNEWS_PARSER_VERSION,
};

#[derive(Debug, Deserialize)]
struct HackerNewsItem {
    id: Value,
    #[serde(rename = "type")]
    item_type: Option<String>,
    title: Option<String>,
    url: Option<String>,
    time: Option<Value>,
    by: Option<String>,
    descendants: Option<Value>,
    #[serde(default)]
    deleted: bool,
    #[serde(default)]
    dead: bool,
}

/// Parses a bounded JSON response containing one or more Hacker News items.
///
/// The official API exposes story records individually. Accepting a JSON
/// array here keeps the parser deterministic and lets the HTTP adapter batch
/// a bounded set of already authorized item responses without changing the
/// parser contract. Only story metadata is retained; comments, polls, jobs,
/// deleted records, dead records, and stories without a usable URL are
/// rejected or diagnosed before they can enter a feed snapshot.
pub fn parse_hackernews(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    validate_source_id(source_id)?;
    if input.len() > limits.max_bytes {
        return Err(CrawlError::InputTooLarge {
            actual: input.len(),
            max: limits.max_bytes,
        });
    }

    let root: Value =
        from_slice(input).map_err(|error| CrawlError::MalformedJson(error.to_string()))?;
    check_json_depth(&root, limits.max_depth)?;
    let values = match root {
        Value::Array(items) => items,
        Value::Object(_) => vec![root],
        Value::Null => Vec::new(),
        _ => {
            return Err(CrawlError::MalformedJson(
                "root must be an object or array".to_owned(),
            ));
        }
    };
    if values.len() > limits.max_items {
        return Err(CrawlError::ItemLimitExceeded {
            max: limits.max_items,
        });
    }

    let mut items = Vec::new();
    let mut diagnostics = Vec::new();
    let mut seen = BTreeSet::new();
    for (item_index, value) in values.into_iter().enumerate() {
        let item: HackerNewsItem = serde_json::from_value(value)
            .map_err(|error| CrawlError::MalformedJson(error.to_string()))?;
        if item.deleted {
            diagnostics.push(CrawlDiagnostic::Skipped {
                item_index,
                reason: "deleted item",
            });
            continue;
        }
        if item.dead {
            diagnostics.push(CrawlDiagnostic::Skipped {
                item_index,
                reason: "dead item",
            });
            continue;
        }
        if item.item_type.as_deref() != Some("story") {
            diagnostics.push(CrawlDiagnostic::Skipped {
                item_index,
                reason: "non-story item",
            });
            continue;
        }
        let id = normalize_id(&item.id).ok_or_else(|| CrawlError::InvalidItem {
            item_index,
            message: "story id must be a positive integer".to_owned(),
        })?;
        if id.encode_utf16().count() > field_limit("id", &limits) {
            return Err(CrawlError::FieldTooLong {
                item_index,
                field: "id",
                max: field_limit("id", &limits),
            });
        }
        let title = required_text(
            item.title,
            item_index,
            "title",
            field_limit("title", &limits),
        )?;
        let Some(raw_url) = item.url else {
            diagnostics.push(CrawlDiagnostic::Skipped {
                item_index,
                reason: "story has no URL",
            });
            continue;
        };
        if raw_url.encode_utf16().count() > field_limit("url", &limits) {
            return Err(CrawlError::FieldTooLong {
                item_index,
                field: "url",
                max: field_limit("url", &limits),
            });
        }
        let Some(url) = canonical_url(&raw_url) else {
            diagnostics.push(CrawlDiagnostic::Skipped {
                item_index,
                reason: "story URL is invalid",
            });
            continue;
        };
        let timestamp = normalize_time(item.time, item_index)?;
        let author = optional_text(item.by, item_index, "by", limits.max_text_utf16)?;
        let descendants = normalize_descendants(item.descendants, item_index)?;
        if !seen.insert(url.clone()) {
            diagnostics.push(CrawlDiagnostic::Duplicate {
                item_index,
                canonical_key: url,
            });
            continue;
        }
        items.push(CrawledArticle {
            source_id: source_id.to_owned(),
            item: NewsItem {
                id: Value::String(id),
                title,
                url: url.clone(),
                mobile_url: None,
                pub_date: Some(Value::from(timestamp)),
                extra: None,
            },
            canonical_key: url,
            summary: None,
            author,
            descendants,
        });
    }

    let status = if items.is_empty() {
        CrawlStatus::Empty
    } else {
        CrawlStatus::Complete
    };
    let health = if items.is_empty() {
        CrawlHealth::Empty
    } else if diagnostics.is_empty() {
        CrawlHealth::Healthy
    } else {
        CrawlHealth::HealthyWithDiagnostics
    };
    Ok(CrawlBatch {
        source_id: source_id.to_owned(),
        format: FeedFormat::HackerNewsApi,
        parser_version: HACKERNEWS_PARSER_VERSION,
        status,
        health,
        items,
        diagnostics,
    })
}

fn normalize_id(value: &Value) -> Option<String> {
    match value {
        Value::Number(number) => number
            .as_u64()
            .filter(|id| *id > 0)
            .map(|id| id.to_string()),
        Value::String(value) => {
            let value = value.trim();
            (!value.is_empty()
                && value.chars().all(|character| character.is_ascii_digit())
                && value != "0")
                .then(|| value.to_owned())
        }
        _ => None,
    }
}

fn normalize_time(value: Option<Value>, item_index: usize) -> Result<u64, CrawlError> {
    let Some(value) = value else {
        return Err(CrawlError::MissingField {
            item_index,
            field: "time",
        });
    };
    let seconds = match value {
        Value::Number(number) => number.as_u64(),
        Value::String(value) => value.trim().parse::<u64>().ok(),
        _ => None,
    }
    .filter(|seconds| *seconds > 0)
    .ok_or_else(|| CrawlError::InvalidItem {
        item_index,
        message: "story time must be a positive Unix timestamp".to_owned(),
    })?;
    seconds
        .checked_mul(1_000)
        .ok_or_else(|| CrawlError::InvalidItem {
            item_index,
            message: "story time overflows milliseconds".to_owned(),
        })
}

fn normalize_descendants(
    value: Option<Value>,
    item_index: usize,
) -> Result<Option<u64>, CrawlError> {
    let Some(value) = value else {
        return Ok(None);
    };
    match value {
        Value::Number(number) => number
            .as_u64()
            .map(Some)
            .ok_or_else(|| CrawlError::InvalidItem {
                item_index,
                message: "descendants must be a non-negative integer".to_owned(),
            }),
        Value::String(value) => {
            value
                .trim()
                .parse::<u64>()
                .map(Some)
                .map_err(|_| CrawlError::InvalidItem {
                    item_index,
                    message: "descendants must be a non-negative integer".to_owned(),
                })
        }
        _ => Err(CrawlError::InvalidItem {
            item_index,
            message: "descendants must be a non-negative integer".to_owned(),
        }),
    }
}

fn required_text(
    value: Option<String>,
    item_index: usize,
    field: &'static str,
    max: usize,
) -> Result<String, CrawlError> {
    let value = value.unwrap_or_default().trim().to_owned();
    if value.is_empty() {
        return Err(CrawlError::MissingField { item_index, field });
    }
    if value.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field,
            max,
        });
    }
    Ok(value)
}

fn optional_text(
    value: Option<String>,
    item_index: usize,
    field: &'static str,
    max: usize,
) -> Result<Option<String>, CrawlError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Ok(None);
    }
    if value.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field,
            max,
        });
    }
    Ok(Some(value))
}

fn validate_source_id(source_id: &str) -> Result<(), CrawlError> {
    let value = source_id.trim();
    if value.is_empty()
        || value.encode_utf16().count() > 160
        || value
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(CrawlError::InvalidSourceId);
    }
    Ok(())
}

fn field_limit(field: &str, limits: &CrawlLimits) -> usize {
    let contract_limit = match field {
        "id" => 160,
        "title" => 500,
        "url" => 4_096,
        _ => usize::MAX,
    };
    limits.max_text_utf16.min(contract_limit)
}

pub(crate) fn check_json_depth(root: &Value, max: usize) -> Result<(), CrawlError> {
    let mut pending = vec![(root, 1_usize)];
    while let Some((value, depth)) = pending.pop() {
        if depth > max {
            return Err(CrawlError::DepthLimitExceeded { max });
        }
        let child_depth = depth.saturating_add(1);
        match value {
            Value::Array(items) => {
                pending.extend(items.iter().map(|item| (item, child_depth)));
            }
            Value::Object(fields) => {
                pending.extend(fields.values().map(|item| (item, child_depth)));
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    Ok(())
}
