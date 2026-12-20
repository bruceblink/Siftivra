//! Validated read-only history search and registered-event page contracts.
//!
//! These DTOs describe the S2 wire boundary. They do not perform HTTP I/O and
//! do not project malformed rows into reading state. Callers must validate a
//! response with the request context before using any returned item.

use serde::{Deserialize, Serialize};

use crate::types::{ApiError, NewsItem};

const MAX_KEY_LENGTH: usize = 128;
const MAX_TITLE_LENGTH: usize = 500;
const MAX_SOURCE_IDS: usize = 512;
pub const ARCHIVE_EVENT_PAGE_LIMIT: usize = 30;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArticleSearchStatus {
    Ok,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ArticleSearchMode {
    Fts,
    Like,
    Unavailable,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleSearchItem {
    pub article_key: String,
    pub canonical_url: String,
    pub title: String,
    #[serde(default)]
    pub published_at: Option<serde_json::Value>,
    #[serde(default)]
    pub event_id: Option<String>,
    pub source_ids: Vec<String>,
    pub item: NewsItem,
    #[serde(default)]
    pub score: Option<f64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ArticleSearchData {
    pub status: ArticleSearchStatus,
    #[serde(rename = "searchMode")]
    pub search_mode: ArticleSearchMode,
    pub query: String,
    pub items: Vec<ArticleSearchItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleSearchMeta {
    pub generated_at: f64,
    pub item_count: usize,
    #[serde(default)]
    pub source_id: Option<String>,
    #[serde(default)]
    pub since: Option<serde_json::Value>,
    pub limit: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ArticleSearchResponse {
    pub data: ArticleSearchData,
    pub meta: ArticleSearchMeta,
    #[serde(default)]
    pub errors: Vec<ApiError>,
}

/// Request values that must be echoed by an article search response.
#[derive(Clone, Debug, PartialEq)]
pub struct ArticleSearchRequest {
    pub query: String,
    pub source_id: Option<String>,
    pub since: Option<serde_json::Value>,
    pub limit: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleEventData {
    pub event_id: String,
    #[serde(default)]
    pub canonical_event_id: Option<String>,
    pub registered_at: u64,
    pub items: Vec<ArticleSearchItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleEventMeta {
    pub generated_at: f64,
    pub item_count: usize,
    pub limit: usize,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ArticleEventResponse {
    pub data: ArticleEventData,
    pub meta: ArticleEventMeta,
    #[serde(default)]
    pub errors: Vec<ApiError>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArticleEventRequest {
    pub event_id: String,
    pub after: Option<String>,
    pub expected_identity: Option<ArticleEventIdentity>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArticleEventIdentity {
    pub canonical_event_id: String,
    pub registered_at: u64,
}

impl ArticleEventResponse {
    pub fn identity(&self) -> Option<ArticleEventIdentity> {
        let canonical_event_id = self
            .data
            .canonical_event_id
            .as_deref()
            .unwrap_or(self.data.event_id.as_str());
        (valid_event_key(canonical_event_id) && self.data.registered_at > 0).then(|| {
            ArticleEventIdentity {
                canonical_event_id: canonical_event_id.to_owned(),
                registered_at: self.data.registered_at,
            }
        })
    }

    pub fn validate(&self, request: &ArticleEventRequest) -> Result<(), HistoryValidationError> {
        if !valid_event_key(&request.event_id)
            || request.event_id != self.data.event_id
            || !valid_event_key(&self.data.event_id)
            || self.data.registered_at == 0
            || request
                .after
                .as_deref()
                .is_some_and(|after| !valid_archive_key(after))
        {
            return Err(HistoryValidationError::InvalidEventIdentity);
        }
        let identity = self
            .identity()
            .ok_or(HistoryValidationError::InvalidEventIdentity)?;
        if let Some(expected) = &request.expected_identity
            && expected != &identity
        {
            return Err(HistoryValidationError::IdentityChanged);
        }
        if !valid_generated_at(self.meta.generated_at)
            || self.meta.limit != ARCHIVE_EVENT_PAGE_LIMIT
            || self.meta.item_count != self.data.items.len()
            || self.meta.item_count > self.meta.limit
        {
            return Err(HistoryValidationError::InvalidEventMeta);
        }
        if self.errors.len() > 512 {
            return Err(HistoryValidationError::InvalidErrors);
        }
        if let Some(cursor) = &self.meta.next_cursor
            && (!valid_archive_key(cursor)
                || request
                    .after
                    .as_deref()
                    .is_some_and(|after| cursor.as_str() <= after)
                || self
                    .data
                    .items
                    .iter()
                    .any(|item| valid_archive_key(&item.article_key) && item.article_key > *cursor))
        {
            return Err(HistoryValidationError::InvalidCursor);
        }
        for item in &self.data.items {
            item.validate()
                .map_err(|_| HistoryValidationError::InvalidEventRow)?;
        }
        Ok(())
    }
}

impl ArticleSearchResponse {
    pub fn validate(&self, request: &ArticleSearchRequest) -> Result<(), HistoryValidationError> {
        let query = request.query.trim();
        if !valid_query(query)
            || self.data.query != query
            || self.meta.source_id != request.source_id
            || self.meta.since != request.since
            || self.meta.limit != request.limit
            || !(1..=100).contains(&request.limit)
            || request
                .source_id
                .as_deref()
                .is_some_and(|source| !valid_source_id(source))
            || request
                .since
                .as_ref()
                .is_some_and(|since| !valid_wire_date(since))
        {
            return Err(HistoryValidationError::InvalidSearchEcho);
        }
        if !valid_generated_at(self.meta.generated_at)
            || self.meta.item_count != self.data.items.len()
            || self.meta.item_count > self.meta.limit
            || self.errors.len() > 512
        {
            return Err(HistoryValidationError::InvalidSearchMeta);
        }
        if self.data.status == ArticleSearchStatus::Unavailable {
            if self.data.search_mode != ArticleSearchMode::Unavailable
                || !self.data.items.is_empty()
            {
                return Err(HistoryValidationError::InvalidSearchMode);
            }
        } else if self.data.search_mode == ArticleSearchMode::Unavailable {
            return Err(HistoryValidationError::InvalidSearchMode);
        }
        for item in &self.data.items {
            item.validate()
                .map_err(|_| HistoryValidationError::InvalidSearchItem)?;
        }
        Ok(())
    }
}

impl ArticleSearchItem {
    fn validate(&self) -> Result<(), ()> {
        if !valid_archive_key(&self.article_key)
            || self.title.trim().is_empty()
            || self.title.chars().count() > MAX_TITLE_LENGTH
            || !valid_http_url(&self.canonical_url)
            || self.source_ids.is_empty()
            || self.source_ids.len() > MAX_SOURCE_IDS
            || self.source_ids.iter().any(|id| !valid_source_id(id))
            || self
                .source_ids
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != self.source_ids.len()
            || self.score.is_some_and(|score| !score.is_finite())
        {
            return Err(());
        }
        if let Some(event_id) = &self.event_id
            && !valid_event_key(event_id)
        {
            return Err(());
        }
        if let Some(published_at) = &self.published_at
            && !valid_wire_date(published_at)
        {
            return Err(());
        }
        if !valid_wire_id(&self.item.id)
            || self.item.title.trim().is_empty()
            || self.item.title.chars().count() > MAX_TITLE_LENGTH
            || !valid_http_url(&self.item.url)
        {
            return Err(());
        }
        if let Some(mobile_url) = &self.item.mobile_url
            && !valid_http_url(mobile_url)
        {
            return Err(());
        }
        if let Some(pub_date) = &self.item.pub_date
            && !valid_wire_date(pub_date)
        {
            return Err(());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryValidationError {
    InvalidSearchEcho,
    InvalidSearchMeta,
    InvalidSearchMode,
    InvalidSearchItem,
    InvalidEventIdentity,
    IdentityChanged,
    InvalidEventMeta,
    InvalidEventRow,
    InvalidCursor,
    InvalidErrors,
}

fn valid_query(value: &str) -> bool {
    let units = value.encode_utf16().count();
    (1..=256).contains(&units)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.chars().count() <= 160
        && value
            .chars()
            .all(|ch| !ch.is_control() && !ch.is_whitespace())
}

/// Source identifiers are extensible (`ext.<plugin>.<channel>` is valid), but
/// must start with an ASCII letter or digit so they cannot be confused with a
/// path, punctuation-only token, or an empty namespace component.
fn valid_source_id(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && value.chars().count() <= 160
        && characters.all(|character| !character.is_control() && !character.is_whitespace())
}

fn valid_archive_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_KEY_LENGTH
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
}

fn valid_event_key(value: &str) -> bool {
    valid_archive_key(value) && !value.starts_with("candidate-")
}

fn valid_generated_at(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn valid_wire_id(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => valid_id(value),
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|value| value.is_finite()),
        _ => false,
    }
}

fn valid_wire_date(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => {
            !value.trim().is_empty() && value.chars().count() <= 128
        }
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|value| value.is_finite()),
        _ => false,
    }
}

fn valid_http_url(value: &str) -> bool {
    let Some((scheme, remainder)) = value.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || remainder.is_empty()
        || remainder.chars().any(|character| {
            character.is_whitespace() || character.is_control() || character == '\\'
        })
    {
        return false;
    }
    let authority = remainder.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    if authority.starts_with('[') {
        let Some(close) = authority.find(']') else {
            return false;
        };
        let suffix = &authority[close + 1..];
        if !suffix.is_empty() {
            let Some(port) = suffix.strip_prefix(':') else {
                return false;
            };
            if port.is_empty() || port.parse::<u16>().is_err() {
                return false;
            }
        }
    } else {
        if authority.matches(':').count() > 1 {
            return false;
        }
        if let Some((host, port)) = authority.rsplit_once(':')
            && (host.is_empty() || port.is_empty() || port.parse::<u16>().is_err())
        {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str) -> ArticleSearchItem {
        ArticleSearchItem {
            article_key: key.into(),
            canonical_url: "https://example.test/article".into(),
            title: "An article".into(),
            published_at: Some(serde_json::json!(1_780_000_000_000_u64)),
            event_id: Some("event".into()),
            source_ids: vec!["rss".into()],
            item: NewsItem {
                id: serde_json::json!("article"),
                title: "An article".into(),
                url: "https://example.test/article".into(),
                mobile_url: None,
                pub_date: Some(serde_json::json!(1_780_000_000_000_u64)),
                extra: None,
            },
            score: None,
        }
    }

    fn search(
        status: ArticleSearchStatus,
        mode: ArticleSearchMode,
        items: Vec<ArticleSearchItem>,
    ) -> ArticleSearchResponse {
        ArticleSearchResponse {
            data: ArticleSearchData {
                status,
                search_mode: mode,
                query: "rust".into(),
                items,
            },
            meta: ArticleSearchMeta {
                generated_at: 1_780_000_000_000.0,
                item_count: 0,
                source_id: Some("rss".into()),
                since: None,
                limit: 20,
            },
            errors: Vec::new(),
        }
    }

    #[test]
    fn search_validates_echoes_and_unavailable_mode() {
        let mut response = search(
            ArticleSearchStatus::Ok,
            ArticleSearchMode::Fts,
            vec![item("a")],
        );
        response.meta.item_count = 1;
        let request = ArticleSearchRequest {
            query: " rust ".into(),
            source_id: Some("rss".into()),
            since: None,
            limit: 20,
        };
        assert_eq!(response.validate(&request), Ok(()));

        let unavailable = search(
            ArticleSearchStatus::Unavailable,
            ArticleSearchMode::Unavailable,
            Vec::new(),
        );
        assert_eq!(unavailable.validate(&request), Ok(()));
    }

    #[test]
    fn search_rejects_utf16_overlong_query_and_invalid_mode() {
        let response = search(
            ArticleSearchStatus::Ok,
            ArticleSearchMode::Unavailable,
            Vec::new(),
        );
        let request = ArticleSearchRequest {
            query: "😀".repeat(129),
            source_id: Some("rss".into()),
            since: None,
            limit: 20,
        };
        assert_eq!(
            response.validate(&request),
            Err(HistoryValidationError::InvalidSearchEcho)
        );
        assert!(!valid_query(&"😀".repeat(129)));
    }

    #[test]
    fn history_wire_vectors_reject_bad_source_starts_and_url_authorities() {
        let mut response = search(
            ArticleSearchStatus::Ok,
            ArticleSearchMode::Fts,
            vec![item("a")],
        );
        response.meta.item_count = 1;
        let valid_request = ArticleSearchRequest {
            query: "rust".into(),
            source_id: Some("rss".into()),
            since: None,
            limit: 20,
        };

        let mut invalid_request = valid_request.clone();
        invalid_request.source_id = Some(".rss".into());
        assert_eq!(
            response.validate(&invalid_request),
            Err(HistoryValidationError::InvalidSearchEcho)
        );

        response.data.items[0].source_ids = vec![".rss".into()];
        assert_eq!(
            response.validate(&valid_request),
            Err(HistoryValidationError::InvalidSearchItem)
        );

        for url in [
            "https:///missing-host",
            "https://user@example.test/article",
            "https://example.test:bad/article",
        ] {
            let mut invalid = item("url");
            invalid.canonical_url = url.into();
            invalid.item.url = url.into();
            response.data.items = vec![invalid];
            assert_eq!(
                response.validate(&valid_request),
                Err(HistoryValidationError::InvalidSearchItem),
                "URL vector {url:?} must be rejected"
            );
        }

        let mut loopback = item("loopback");
        loopback.canonical_url = "https://127.0.0.1:4444/article".into();
        loopback.item.url = loopback.canonical_url.clone();
        response.data.items = vec![loopback];
        assert_eq!(response.validate(&valid_request), Ok(()));
    }

    #[test]
    fn history_wire_vectors_record_time_and_error_compatibility_difference() {
        // The fixed TS baseline applies articleMilliseconds and an empty errors
        // tuple to archive envelopes. Rust keeps the older permissive boundary
        // until an approved contract change chooses to tighten it.
        let mut search_response = search(
            ArticleSearchStatus::Ok,
            ArticleSearchMode::Fts,
            vec![item("compat")],
        );
        search_response.meta.item_count = 1;
        search_response.meta.generated_at = 0.0;
        search_response.errors.push(ApiError {
            code: None,
            source_id: None,
            message: "diagnostic".into(),
        });
        let request = ArticleSearchRequest {
            query: "rust".into(),
            source_id: Some("rss".into()),
            since: None,
            limit: 20,
        };
        assert_eq!(search_response.validate(&request), Ok(()));

        let event_response = ArticleEventResponse {
            data: ArticleEventData {
                event_id: "event".into(),
                canonical_event_id: None,
                registered_at: 8_640_000_000_000_001,
                items: Vec::new(),
            },
            meta: ArticleEventMeta {
                generated_at: 0.0,
                item_count: 0,
                limit: ARCHIVE_EVENT_PAGE_LIMIT,
                next_cursor: None,
            },
            errors: vec![ApiError {
                code: None,
                source_id: None,
                message: "diagnostic".into(),
            }],
        };
        let event_request = ArticleEventRequest {
            event_id: "event".into(),
            after: None,
            expected_identity: None,
        };
        assert_eq!(event_response.validate(&event_request), Ok(()));
    }

    #[test]
    fn event_validates_identity_limit_and_cursor_progress() {
        let response = ArticleEventResponse {
            data: ArticleEventData {
                event_id: "event".into(),
                canonical_event_id: None,
                registered_at: 1_780_000_000_000,
                items: vec![item("b")],
            },
            meta: ArticleEventMeta {
                generated_at: 1_780_000_000_000.0,
                item_count: 1,
                limit: ARCHIVE_EVENT_PAGE_LIMIT,
                next_cursor: Some("d".into()),
            },
            errors: Vec::new(),
        };
        let request = ArticleEventRequest {
            event_id: "event".into(),
            after: Some("a".into()),
            expected_identity: None,
        };
        assert_eq!(response.validate(&request), Ok(()));
        assert_eq!(response.identity().unwrap().canonical_event_id, "event");
    }

    #[test]
    fn event_accepts_empty_page_with_an_advancing_cursor() {
        let response = ArticleEventResponse {
            data: ArticleEventData {
                event_id: "event".into(),
                canonical_event_id: None,
                registered_at: 1_780_000_000_000,
                items: Vec::new(),
            },
            meta: ArticleEventMeta {
                generated_at: 1_780_000_000_000.0,
                item_count: 0,
                limit: ARCHIVE_EVENT_PAGE_LIMIT,
                next_cursor: Some("d".into()),
            },
            errors: Vec::new(),
        };
        let request = ArticleEventRequest {
            event_id: "event".into(),
            after: Some("b".into()),
            expected_identity: None,
        };

        assert_eq!(response.validate(&request), Ok(()));
    }

    #[test]
    fn event_rejects_candidate_identity_stale_cursor_and_changed_identity() {
        let mut response = ArticleEventResponse {
            data: ArticleEventData {
                event_id: "candidate-event".into(),
                canonical_event_id: None,
                registered_at: 1,
                items: Vec::new(),
            },
            meta: ArticleEventMeta {
                generated_at: 1.0,
                item_count: 0,
                limit: ARCHIVE_EVENT_PAGE_LIMIT,
                next_cursor: None,
            },
            errors: Vec::new(),
        };
        let request = ArticleEventRequest {
            event_id: "candidate-event".into(),
            after: None,
            expected_identity: None,
        };
        assert_eq!(
            response.validate(&request),
            Err(HistoryValidationError::InvalidEventIdentity)
        );

        response.data.event_id = "event".into();
        response.data.items = vec![item("z")];
        response.meta.item_count = 1;
        response.meta.next_cursor = Some("b".into());
        let stale = ArticleEventRequest {
            event_id: "event".into(),
            after: Some("b".into()),
            expected_identity: None,
        };
        assert_eq!(
            response.validate(&stale),
            Err(HistoryValidationError::InvalidCursor)
        );

        let mut valid = response;
        valid.meta.next_cursor = None;
        let changed = ArticleEventRequest {
            event_id: "event".into(),
            after: None,
            expected_identity: Some(ArticleEventIdentity {
                canonical_event_id: "other".into(),
                registered_at: 1,
            }),
        };
        assert_eq!(
            valid.validate(&changed),
            Err(HistoryValidationError::IdentityChanged)
        );
    }
}
