//! JSON parsing for GitHub release and commit responses.

use std::collections::BTreeSet;

use serde_json::{Map, Value, from_slice, json};
use siftivra_contract::NewsItem;

use super::{
    append_article, check_input_size, check_json_depth, first_line, github_url, make_batch,
    text_limit, validate_source_id,
};
use crate::{CrawlBatch, CrawlError, CrawlLimits, CrawledArticle, GitHubFeedKind};

pub(super) fn parse_json(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
    kind: GitHubFeedKind,
) -> Result<CrawlBatch, CrawlError> {
    validate_source_id(source_id)?;
    check_input_size(input, limits)?;
    let root: Value =
        from_slice(input).map_err(|error| CrawlError::MalformedJson(error.to_string()))?;
    check_json_depth(&root, limits.max_depth)?;
    let values = match root {
        Value::Array(items) => items,
        Value::Object(fields) => vec![Value::Object(fields)],
        Value::Null => Vec::new(),
        _ => {
            return Err(CrawlError::MalformedJson(
                "GitHub response root must be an object, array, or null".to_owned(),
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
    for (item_index, value) in values.iter().enumerate() {
        let fields = value.as_object().ok_or_else(|| {
            CrawlError::MalformedJson("GitHub response item must be an object".to_owned())
        })?;
        let mut article = if kind.is_release() {
            parse_release_json(fields, item_index, &limits)?
        } else {
            parse_commit_json(fields, item_index, &limits)?
        };
        article.source_id = source_id.to_owned();
        append_article(article, item_index, &mut seen, &mut items, &mut diagnostics);
    }
    Ok(make_batch(source_id, kind, items, diagnostics))
}

fn parse_release_json(
    fields: &Map<String, Value>,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<CrawledArticle, CrawlError> {
    let id = platform_id(fields.get("id"), item_index, limits)?;
    let tag = optional_text(fields.get("tag_name"), item_index, "tag_name", limits)?;
    let name = optional_text(fields.get("name"), item_index, "name", limits)?;
    let title = name.or(tag).ok_or(CrawlError::MissingField {
        item_index,
        field: "title",
    })?;
    let raw_url = required_json_text(fields, "html_url", item_index, "url", limits, 4_096)?;
    let url = github_url(&raw_url).ok_or(CrawlError::InvalidUrl { item_index })?;
    let draft = optional_bool(fields.get("draft"), item_index, "draft")?.unwrap_or(false);
    let prerelease =
        optional_bool(fields.get("prerelease"), item_index, "prerelease")?.unwrap_or(false);
    let date = release_date(fields, item_index, limits, draft)?;
    let author = nested_login(fields.get("author"), item_index, limits)?;
    Ok(CrawledArticle {
        source_id: String::new(),
        item: NewsItem {
            id: Value::String(id),
            title,
            url: url.clone(),
            mobile_url: None,
            pub_date: date.map(Value::String),
            extra: Some(json!({"draft": draft, "prerelease": prerelease})),
        },
        canonical_key: url,
        summary: None,
        author,
        descendants: None,
    })
}

fn parse_commit_json(
    fields: &Map<String, Value>,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<CrawledArticle, CrawlError> {
    let id = required_json_text(fields, "sha", item_index, "id", limits, 160)?;
    let raw_url = required_json_text(fields, "html_url", item_index, "url", limits, 4_096)?;
    let url = github_url(&raw_url).ok_or(CrawlError::InvalidUrl { item_index })?;
    let commit =
        fields
            .get("commit")
            .and_then(Value::as_object)
            .ok_or(CrawlError::MissingField {
                item_index,
                field: "commit",
            })?;
    let message = required_object_text(commit, "message", item_index)?;
    let title = first_line(&message).trim().to_owned();
    if title.is_empty() {
        return Err(CrawlError::MissingField {
            item_index,
            field: "title",
        });
    }
    if title.encode_utf16().count() > text_limit(limits, 500) {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field: "title",
            max: text_limit(limits, 500),
        });
    }
    let date = commit_date(commit, item_index, limits)?;
    let author = match nested_login(fields.get("author"), item_index, limits)? {
        Some(author) => Some(author),
        None => nested_login(commit.get("author"), item_index, limits)?,
    };
    Ok(CrawledArticle {
        source_id: String::new(),
        item: NewsItem {
            id: Value::String(id),
            title,
            url: url.clone(),
            mobile_url: None,
            pub_date: Some(Value::String(date)),
            extra: None,
        },
        canonical_key: url,
        summary: None,
        author,
        descendants: None,
    })
}

fn release_date(
    fields: &Map<String, Value>,
    item_index: usize,
    limits: &CrawlLimits,
    draft: bool,
) -> Result<Option<String>, CrawlError> {
    let Some(value) = fields.get("published_at") else {
        return if draft {
            Ok(None)
        } else {
            Err(CrawlError::MissingField {
                item_index,
                field: "published_at",
            })
        };
    };
    if value.is_null() {
        return if draft {
            Ok(None)
        } else {
            Err(CrawlError::MissingField {
                item_index,
                field: "published_at",
            })
        };
    }
    required_value_text(Some(value), item_index, "published_at", limits, 128).map(Some)
}

fn commit_date(
    commit: &Map<String, Value>,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<String, CrawlError> {
    let author_date = commit
        .get("author")
        .and_then(Value::as_object)
        .and_then(|author| author.get("date"));
    let committer_date = commit
        .get("committer")
        .and_then(Value::as_object)
        .and_then(|committer| committer.get("date"));
    let value = author_date
        .filter(|value| !value.is_null())
        .or_else(|| committer_date.filter(|value| !value.is_null()));
    required_value_text(value, item_index, "committed_at", limits, 128)
}

fn platform_id(
    value: Option<&Value>,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<String, CrawlError> {
    let id = match value {
        Some(Value::Number(number)) => number
            .as_u64()
            .filter(|number| *number > 0)
            .map(|number| number.to_string()),
        Some(Value::String(value)) if !value.trim().is_empty() => Some(value.trim().to_owned()),
        _ => None,
    }
    .ok_or(CrawlError::MissingField {
        item_index,
        field: "id",
    })?;
    if id.encode_utf16().count() > text_limit(limits, 160) {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field: "id",
            max: text_limit(limits, 160),
        });
    }
    Ok(id)
}

fn required_json_text(
    fields: &Map<String, Value>,
    key: &str,
    item_index: usize,
    error_field: &'static str,
    limits: &CrawlLimits,
    contract_max: usize,
) -> Result<String, CrawlError> {
    required_value_text(
        fields.get(key),
        item_index,
        error_field,
        limits,
        contract_max,
    )
}

fn required_object_text(
    fields: &Map<String, Value>,
    key: &'static str,
    item_index: usize,
) -> Result<String, CrawlError> {
    let Some(value) = fields.get(key) else {
        return Err(CrawlError::MissingField {
            item_index,
            field: key,
        });
    };
    if value.is_null() {
        return Err(CrawlError::MissingField {
            item_index,
            field: key,
        });
    }
    let Value::String(value) = value else {
        return Err(CrawlError::InvalidItem {
            item_index,
            message: format!("{key} must be a string"),
        });
    };
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(CrawlError::MissingField {
            item_index,
            field: key,
        });
    }
    Ok(value)
}

fn required_value_text(
    value: Option<&Value>,
    item_index: usize,
    field: &'static str,
    limits: &CrawlLimits,
    contract_max: usize,
) -> Result<String, CrawlError> {
    let Some(value) = value else {
        return Err(CrawlError::MissingField { item_index, field });
    };
    if value.is_null() {
        return Err(CrawlError::MissingField { item_index, field });
    }
    let Value::String(value) = value else {
        return Err(CrawlError::InvalidItem {
            item_index,
            message: format!("{field} must be a string"),
        });
    };
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Err(CrawlError::MissingField { item_index, field });
    }
    let max = text_limit(limits, contract_max);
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
    value: Option<&Value>,
    item_index: usize,
    field: &'static str,
    limits: &CrawlLimits,
) -> Result<Option<String>, CrawlError> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_null() {
        return Ok(None);
    }
    let Value::String(value) = value else {
        return Err(CrawlError::InvalidItem {
            item_index,
            message: format!("{field} must be a string or null"),
        });
    };
    let value = value.trim().to_owned();
    if value.is_empty() {
        return Ok(None);
    }
    let max = text_limit(limits, 500);
    if value.encode_utf16().count() > max {
        return Err(CrawlError::FieldTooLong {
            item_index,
            field,
            max,
        });
    }
    Ok(Some(value))
}

fn optional_bool(
    value: Option<&Value>,
    item_index: usize,
    field: &'static str,
) -> Result<Option<bool>, CrawlError> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(value)) => Ok(Some(*value)),
        Some(_) => Err(CrawlError::InvalidItem {
            item_index,
            message: format!("{field} must be a boolean or null"),
        }),
    }
}

fn nested_login(
    value: Option<&Value>,
    item_index: usize,
    limits: &CrawlLimits,
) -> Result<Option<String>, CrawlError> {
    let Some(value) = value else {
        return Ok(None);
    };
    let Some(fields) = value.as_object() else {
        return Ok(None);
    };
    optional_text(
        fields.get("login").or_else(|| fields.get("name")),
        item_index,
        "author",
        limits,
    )
}
