//! Independent projection for archive rows.
//!
//! The normal history decoder keeps a strict page contract: one invalid row
//! rejects the page. This module provides an explicit, opt-in row projection
//! for callers that need to retain valid siblings from a degraded page. It
//! never changes the strict `ArticleSearchResponse::validate` behavior.

use serde::Deserialize;
use serde_json::Value;

use crate::history::{
    ARCHIVE_EVENT_PAGE_LIMIT, ArticleEventMeta, ArticleEventPage, ArticleEventPageRow,
    ArticleEventRequest, ArticleSearchData, ArticleSearchItem, ArticleSearchMeta,
    ArticleSearchMode, ArticleSearchRequest, ArticleSearchResponse, ArticleSearchStatus,
    EventIdentityFields, HistoryValidationError, validate_event_envelope,
};
use crate::history_since::normalize_history_since;
use crate::types::NewsItem;

const MAX_ID_LENGTH: usize = 160;
const MAX_TITLE_LENGTH: usize = 500;
const MAX_DATE_LENGTH: usize = 128;
const MAX_SOURCE_IDS: usize = 512;
const MAX_URL_LENGTH: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub struct ArticleSearchPage {
    pub response: ArticleSearchResponse,
    pub dropped_item_count: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArticleSearchResponse {
    data: RawArticleSearchData,
    meta: ArticleSearchMeta,
    errors: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArticleSearchData {
    status: ArticleSearchStatus,
    search_mode: ArticleSearchMode,
    query: String,
    items: Vec<Value>,
}

/// Checks the search response envelope before projecting independently valid
/// rows. Raw counts and request echoes remain authoritative for validation.
pub fn project_article_search_page(
    value: Value,
    request: &ArticleSearchRequest,
) -> Result<ArticleSearchPage, HistoryValidationError> {
    let raw: RawArticleSearchResponse =
        serde_json::from_value(value).map_err(|_| HistoryValidationError::InvalidSearchMeta)?;
    if !raw.errors.as_array().is_some_and(Vec::is_empty) {
        return Err(HistoryValidationError::InvalidHistoryErrors);
    }
    if raw.meta.item_count != raw.data.items.len() || raw.data.items.len() > request.limit {
        return Err(HistoryValidationError::InvalidSearchMeta);
    }
    let raw_item_count = raw.meta.item_count;

    let mut response = ArticleSearchResponse {
        data: ArticleSearchData {
            status: raw.data.status,
            search_mode: raw.data.search_mode,
            query: raw.data.query,
            items: Vec::new(),
        },
        meta: ArticleSearchMeta {
            item_count: 0,
            ..raw.meta
        },
        errors: Vec::new(),
    };
    response.validate(request)?;
    if response.data.status == ArticleSearchStatus::Unavailable && raw_item_count > 0 {
        return Err(HistoryValidationError::InvalidSearchMode);
    }
    if response.data.status == ArticleSearchStatus::Unavailable {
        return Err(HistoryValidationError::SearchUnavailable);
    }

    let mut dropped_item_count = 0;
    let mut items = Vec::with_capacity(raw.data.items.len());
    let source_id = request.source_id.as_deref().map(str::trim);
    let since_ms = request
        .since
        .as_ref()
        .and_then(normalize_history_since)
        .and_then(|since| since.as_u64());
    for value in raw.data.items {
        let item = serde_json::from_value::<ArticleSearchItem>(value.clone())
            .ok()
            .filter(|item| item.validate().is_ok())
            .or_else(|| project_article_search_item(&value).filter(|item| item.validate().is_ok()));
        let Some(item) = item else {
            dropped_item_count += 1;
            continue;
        };
        if !item.matches_search_scope(source_id, since_ms) {
            return Err(HistoryValidationError::InvalidSearchItem);
        }
        items.push(item);
    }
    if raw_item_count > 0 && items.is_empty() {
        return Err(HistoryValidationError::InvalidSearchItem);
    }

    response.meta.item_count = items.len();
    response.data.items = items;
    Ok(ArticleSearchPage {
        response,
        dropped_item_count,
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArticleEventResponse {
    data: RawArticleEventData,
    meta: ArticleEventMeta,
    errors: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawArticleEventData {
    event_id: String,
    #[serde(default)]
    canonical_event_id: Option<String>,
    registered_at: u64,
    items: Vec<Value>,
}

/// Validates event identity, envelope counts and raw cursor keys before it
/// drops malformed rows individually. The raw page controls pagination while
/// only projected rows can enter the visible article list.
pub fn project_article_event_page(
    value: Value,
    request: &ArticleEventRequest,
) -> Result<ArticleEventPage, HistoryValidationError> {
    let raw: RawArticleEventResponse =
        serde_json::from_value(value).map_err(|_| HistoryValidationError::InvalidEventMeta)?;
    let raw_keys = raw
        .data
        .items
        .iter()
        .map(raw_article_key)
        .collect::<Vec<_>>();
    let identity = validate_event_envelope(
        request,
        EventIdentityFields {
            event_id: &raw.data.event_id,
            canonical_event_id: raw.data.canonical_event_id.as_deref(),
            registered_at: raw.data.registered_at,
        },
        &raw.meta,
        raw.errors
            .as_array()
            .is_some_and(|errors| errors.is_empty()),
        raw_keys,
    )?;

    let raw_item_count = raw.data.items.len();
    let mut rows = Vec::with_capacity(raw_item_count);
    let mut items = Vec::with_capacity(raw_item_count.min(ARCHIVE_EVENT_PAGE_LIMIT));
    for value in raw.data.items {
        let article_key = raw_article_key(&value).map(str::to_owned);
        let item = project_article_search_item(&value);
        rows.push(ArticleEventPageRow {
            article_key,
            visible: item.is_some(),
        });
        if let Some(item) = item {
            items.push(item);
        }
    }
    let dropped_item_count = raw_item_count - items.len();
    Ok(ArticleEventPage {
        event_id: raw.data.event_id,
        identity,
        limit: raw.meta.limit,
        raw_item_count,
        rows,
        items,
        next_cursor: raw.meta.next_cursor,
        dropped_item_count,
    })
}

fn raw_article_key(value: &Value) -> Option<&str> {
    value.as_object()?.get("articleKey")?.as_str()
}

/// Projects each independently valid archive row and drops malformed rows.
/// The returned order is the input order.
pub fn project_article_search_items(values: &[Value]) -> Vec<ArticleSearchItem> {
    values
        .iter()
        .filter_map(project_article_search_item)
        .collect()
}

/// Projects one raw archive row without allowing malformed optional values to
/// enter the typed DTO. Optional `mobileUrl`, `pubDate`, `publishedAt`,
/// `eventId`, and `score` values are omitted when they fail their own boundary.
pub fn project_article_search_item(value: &Value) -> Option<ArticleSearchItem> {
    let object = value.as_object()?;
    let article_key = object.get("articleKey")?.as_str()?;
    if !valid_archive_key(article_key) {
        return None;
    }
    let canonical_url = safe_url(object.get("canonicalUrl")?.as_str()?)?;
    let title = bounded_title(object.get("title")?.as_str()?)?;

    let item = object.get("item")?.as_object()?;
    let id = project_id(item.get("id")?)?;
    let item_title = bounded_title(item.get("title")?.as_str()?)?;
    let item_url = safe_url(item.get("url")?.as_str()?)?;
    let mobile_url = item
        .get("mobileUrl")
        .and_then(Value::as_str)
        .and_then(safe_url);
    let pub_date = item.get("pubDate").and_then(project_date);

    let source_ids = project_source_ids(object.get("sourceIds")?)?;
    let event_id = object
        .get("eventId")
        .and_then(Value::as_str)
        .filter(|value| valid_event_id(value))
        .map(str::to_owned);
    let published_at = object.get("publishedAt").and_then(project_date);
    let score = object
        .get("score")
        .and_then(Value::as_f64)
        .filter(|value| value.is_finite());

    Some(ArticleSearchItem {
        article_key: article_key.to_owned(),
        canonical_url,
        title,
        published_at,
        event_id,
        source_ids,
        item: NewsItem {
            id,
            title: item_title,
            url: item_url,
            mobile_url,
            pub_date,
            extra: None,
        },
        score,
    })
}

fn project_source_ids(value: &Value) -> Option<Vec<String>> {
    let values = value.as_array()?;
    if values.is_empty() || values.len() > MAX_SOURCE_IDS {
        return None;
    }
    let mut source_ids = Vec::with_capacity(values.len());
    for value in values {
        let source_id = value.as_str()?;
        if !valid_source_id(source_id) || source_ids.iter().any(|id| id == source_id) {
            if source_ids.iter().any(|id| id == source_id) {
                continue;
            }
            return None;
        }
        source_ids.push(source_id.to_owned());
    }
    Some(source_ids)
}

fn project_id(value: &Value) -> Option<Value> {
    match value {
        Value::String(value) => {
            let value = value.trim();
            (!value.is_empty() && value.encode_utf16().count() <= MAX_ID_LENGTH)
                .then(|| Value::String(value.to_owned()))
        }
        Value::Number(value) if value.as_f64().is_some_and(f64::is_finite) => {
            Some(Value::Number(value.clone()))
        }
        _ => None,
    }
}

fn project_date(value: &Value) -> Option<Value> {
    match value {
        Value::Number(value) if value.as_f64().is_some_and(f64::is_finite) => {
            Some(Value::Number(value.clone()))
        }
        Value::String(value) => {
            let value = value.trim();
            (!value.is_empty() && value.encode_utf16().count() <= MAX_DATE_LENGTH)
                .then(|| Value::String(value.to_owned()))
        }
        _ => None,
    }
}

fn bounded_title(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty() && value.encode_utf16().count() <= MAX_TITLE_LENGTH)
        .then(|| value.to_owned())
}

fn valid_source_id(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    value.encode_utf16().count() <= MAX_ID_LENGTH
        && first.is_ascii_alphanumeric()
        && chars.all(|character| !character.is_control() && !character.is_whitespace())
}

fn valid_event_id(value: &str) -> bool {
    valid_archive_key(value) && !value.starts_with("candidate-")
}

fn valid_archive_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn safe_url(value: &str) -> Option<String> {
    if value.encode_utf16().count() > MAX_URL_LENGTH
        || value
            .chars()
            .any(|character| character.is_control() || character == '\\')
    {
        return None;
    }
    let value = value.trim();
    let (scheme, remainder) = value.split_once("://")?;
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || remainder.is_empty()
        || remainder.chars().any(char::is_whitespace)
    {
        return None;
    }
    let authority = remainder.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let suffix = &authority[close + 1..];
        if !suffix.is_empty() {
            let port = suffix.strip_prefix(':')?;
            if port.is_empty() || port.parse::<u16>().is_err() {
                return None;
            }
        }
    } else {
        if authority.matches(':').count() > 1 {
            return None;
        }
        if let Some((host, port)) = authority.rsplit_once(':')
            && (host.is_empty() || port.is_empty() || port.parse::<u16>().is_err())
        {
            return None;
        }
    }
    Some(value.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> Value {
        serde_json::json!({
            "articleKey": "article-a",
            "canonicalUrl": " https://example.test/a ",
            "title": " Headline ",
            "sourceIds": ["hackernews", "ext.config.feed", "hackernews"],
            "publishedAt": {},
            "eventId": "candidate-unregistered",
            "item": {
                "id": " a ",
                "title": " Headline ",
                "url": "https://example.test/a",
                "mobileUrl": "javascript:alert(1)",
                "pubDate": {}
            }
        })
    }

    #[test]
    fn projection_keeps_valid_rows_and_deduplicates_sources() {
        let projected = project_article_search_item(&row()).expect("valid row");
        assert_eq!(projected.article_key, "article-a");
        assert_eq!(projected.canonical_url, "https://example.test/a");
        assert_eq!(projected.title, "Headline");
        assert_eq!(projected.source_ids, ["hackernews", "ext.config.feed"]);
        assert_eq!(projected.item.id, serde_json::json!("a"));
        assert_eq!(projected.item.mobile_url, None);
        assert_eq!(projected.published_at, None);
        assert_eq!(projected.event_id, None);
    }

    #[test]
    fn projection_drops_malformed_rows_and_keeps_valid_siblings() {
        let mut invalid = row();
        invalid["canonicalUrl"] = serde_json::json!("javascript:alert(1)");
        let projected = project_article_search_items(&[invalid, row()]);
        assert_eq!(projected.len(), 1);
        assert_eq!(projected[0].article_key, "article-a");
    }

    #[test]
    fn projection_rejects_strict_source_id_and_url_shapes() {
        let mut invalid_source = row();
        invalid_source["sourceIds"] = serde_json::json!(["not valid"]);
        assert!(project_article_search_item(&invalid_source).is_none());

        let mut invalid_url = row();
        invalid_url["item"]["url"] = serde_json::json!("https:///missing-host");
        assert!(project_article_search_item(&invalid_url).is_none());

        let mut missing_source = row();
        missing_source["sourceIds"] = serde_json::json!([]);
        assert!(project_article_search_item(&missing_source).is_none());
    }

    #[test]
    fn projection_matches_history_source_id_bounds() {
        let mut valid = row();
        valid["sourceIds"] = serde_json::json!(["rss/news"]);
        assert!(project_article_search_item(&valid).is_some());

        valid["sourceIds"] = serde_json::json!([format!("a{}", "😀".repeat(79))]);
        assert!(project_article_search_item(&valid).is_some());

        valid["sourceIds"] = serde_json::json!([format!("a{}", "😀".repeat(80))]);
        assert!(project_article_search_item(&valid).is_none());
    }

    #[test]
    fn projection_titles_use_utf16_units_for_the_500_limit() {
        let mut valid = row();
        valid["title"] = serde_json::json!("😀".repeat(250));
        valid["item"]["title"] = serde_json::json!("😀".repeat(250));
        assert!(project_article_search_item(&valid).is_some());

        valid["title"] = serde_json::json!("😀".repeat(251));
        assert!(project_article_search_item(&valid).is_none());

        valid["title"] = serde_json::json!("😀".repeat(250));
        valid["item"]["title"] = serde_json::json!("😀".repeat(251));
        assert!(project_article_search_item(&valid).is_none());
    }

    #[test]
    fn projection_ids_dates_and_urls_use_utf16_units_for_length_limits() {
        let mut valid = row();
        valid["item"]["id"] = serde_json::json!("😀".repeat(80));
        valid["item"]["pubDate"] = serde_json::json!("😀".repeat(64));
        assert!(project_article_search_item(&valid).is_some());

        valid["item"]["id"] = serde_json::json!("😀".repeat(81));
        assert!(project_article_search_item(&valid).is_none());

        valid["item"]["id"] = serde_json::json!("article");
        valid["item"]["pubDate"] = serde_json::json!("😀".repeat(65));
        let projected = project_article_search_item(&valid).expect("date is dropped only");
        assert_eq!(projected.item.pub_date, None);

        let prefix = "https://example.test/";
        let valid_url = format!(
            "{prefix}{}",
            "😀".repeat((4096 - prefix.encode_utf16().count()) / 2)
        );
        valid["canonicalUrl"] = serde_json::json!(valid_url.clone());
        valid["item"]["url"] = serde_json::json!(valid_url.clone());
        assert!(project_article_search_item(&valid).is_some());
        valid["item"]["url"] = serde_json::json!(format!("{valid_url}😀"));
        assert!(project_article_search_item(&valid).is_none());
    }
}
