//! Validated read-only history search and registered-event page contracts.
//!
//! These DTOs describe the S2 wire boundary. They do not perform HTTP I/O and
//! do not project malformed rows into reading state. Callers must validate a
//! response with the request context before using any returned item.

use serde::{Deserialize, Serialize};

use crate::history_since::normalize_history_since;
use crate::types::{ApiError, NewsItem};

const MAX_KEY_LENGTH: usize = 128;
const MAX_TITLE_LENGTH: usize = 500;
const MAX_URL_LENGTH: usize = 4096;
const MAX_SOURCE_IDS: usize = 512;
/// The LatestNews archive envelope timestamp bound in milliseconds.
pub const MAX_ARTICLE_MILLISECONDS: u64 = 8_640_000_000_000_000;
/// Maximum `source` query length accepted by the article search endpoint.
pub const MAX_ARTICLE_SEARCH_SOURCE_ID_LENGTH: usize = 128;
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

/// One raw event row and whether the row can enter the projected article list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArticleEventPageRow {
    pub article_key: Option<String>,
    pub visible: bool,
}

/// A validated event envelope with valid rows projected independently.
#[derive(Clone, Debug, PartialEq)]
pub struct ArticleEventPage {
    pub event_id: String,
    pub identity: ArticleEventIdentity,
    pub limit: usize,
    pub raw_item_count: usize,
    pub rows: Vec<ArticleEventPageRow>,
    pub items: Vec<ArticleSearchItem>,
    pub next_cursor: Option<String>,
    pub dropped_item_count: usize,
}

pub(crate) struct EventIdentityFields<'a> {
    pub(crate) event_id: &'a str,
    pub(crate) canonical_event_id: Option<&'a str>,
    pub(crate) registered_at: u64,
}

impl ArticleEventPage {
    /// Converts an already typed response while preserving its raw page shape.
    /// This path validates every row and is used by callers that already have
    /// a strict `ArticleEventResponse` value.
    pub fn from_strict_response(
        response: ArticleEventResponse,
        request: &ArticleEventRequest,
    ) -> Result<Self, HistoryValidationError> {
        response.validate(request)?;
        let identity = response
            .identity()
            .ok_or(HistoryValidationError::InvalidEventIdentity)?;
        let rows = response
            .data
            .items
            .iter()
            .map(|item| ArticleEventPageRow {
                article_key: Some(item.article_key.clone()),
                visible: true,
            })
            .collect::<Vec<_>>();
        Ok(Self {
            event_id: response.data.event_id,
            identity,
            limit: response.meta.limit,
            raw_item_count: response.meta.item_count,
            rows,
            items: response.data.items,
            next_cursor: response.meta.next_cursor,
            dropped_item_count: 0,
        })
    }
}

impl ArticleEventResponse {
    pub fn identity(&self) -> Option<ArticleEventIdentity> {
        let canonical_event_id = self
            .data
            .canonical_event_id
            .as_deref()
            .unwrap_or(self.data.event_id.as_str());
        (valid_event_key(canonical_event_id) && valid_article_milliseconds(self.data.registered_at))
            .then(|| ArticleEventIdentity {
                canonical_event_id: canonical_event_id.to_owned(),
                registered_at: self.data.registered_at,
            })
    }

    pub fn validate(&self, request: &ArticleEventRequest) -> Result<(), HistoryValidationError> {
        validate_event_envelope(
            request,
            EventIdentityFields {
                event_id: &self.data.event_id,
                canonical_event_id: self.data.canonical_event_id.as_deref(),
                registered_at: self.data.registered_at,
            },
            &self.meta,
            self.errors.is_empty(),
            self.data
                .items
                .iter()
                .map(|item| Some(item.article_key.as_str()))
                .collect::<Vec<_>>(),
        )?;
        for item in &self.data.items {
            item.validate()
                .map_err(|_| HistoryValidationError::InvalidEventRow)?;
        }
        Ok(())
    }
}

/// Validates the event envelope and raw cursor keys before any row projection.
/// Both strict typed responses and independently projected pages use this
/// boundary so identity, metadata, errors, and pagination remain identical.
pub(crate) fn validate_event_envelope(
    request: &ArticleEventRequest,
    identity_fields: EventIdentityFields<'_>,
    meta: &ArticleEventMeta,
    no_errors: bool,
    row_keys: Vec<Option<&str>>,
) -> Result<ArticleEventIdentity, HistoryValidationError> {
    if !valid_event_key(&request.event_id)
        || request.event_id != identity_fields.event_id
        || !valid_event_key(identity_fields.event_id)
        || !valid_article_milliseconds(identity_fields.registered_at)
        || request
            .after
            .as_deref()
            .is_some_and(|after| !valid_archive_key(after))
    {
        return Err(HistoryValidationError::InvalidEventIdentity);
    }
    let canonical_event_id = identity_fields
        .canonical_event_id
        .unwrap_or(identity_fields.event_id);
    if !valid_event_key(canonical_event_id) {
        return Err(HistoryValidationError::InvalidEventIdentity);
    }
    let identity = ArticleEventIdentity {
        canonical_event_id: canonical_event_id.to_owned(),
        registered_at: identity_fields.registered_at,
    };
    if let Some(expected) = &request.expected_identity
        && expected != &identity
    {
        return Err(HistoryValidationError::IdentityChanged);
    }
    if !valid_generated_at(meta.generated_at)
        || meta.limit != ARCHIVE_EVENT_PAGE_LIMIT
        || meta.item_count != row_keys.len()
        || meta.item_count > meta.limit
    {
        return Err(HistoryValidationError::InvalidEventMeta);
    }
    if !no_errors {
        return Err(HistoryValidationError::InvalidHistoryErrors);
    }
    if let Some(cursor) = meta.next_cursor.as_deref()
        && (!valid_archive_key(cursor)
            || request
                .after
                .as_deref()
                .is_some_and(|after| cursor <= after)
            || row_keys
                .into_iter()
                .flatten()
                .any(|key| valid_archive_key(key) && key > cursor))
    {
        return Err(HistoryValidationError::InvalidCursor);
    }
    Ok(identity)
}

impl ArticleSearchResponse {
    pub fn validate(&self, request: &ArticleSearchRequest) -> Result<(), HistoryValidationError> {
        let query = request.query.trim();
        let source_id = request.source_id.as_deref().map(str::trim);
        let since = normalized_since(request.since.as_ref());
        if !valid_query(query)
            || self.data.query != query
            || self.meta.source_id.as_deref() != source_id
            || since != self.meta.since
            || self.meta.limit != request.limit
            || !(1..=100).contains(&request.limit)
            || source_id.is_some_and(|source| !valid_search_source_id(source))
            || (request.since.is_some() && since.is_none())
        {
            return Err(HistoryValidationError::InvalidSearchEcho);
        }
        let since_ms = since.as_ref().and_then(serde_json::Value::as_u64);
        if !valid_generated_at(self.meta.generated_at)
            || self.meta.item_count != self.data.items.len()
            || self.meta.item_count > self.meta.limit
        {
            return Err(HistoryValidationError::InvalidSearchMeta);
        }
        if !self.errors.is_empty() {
            return Err(HistoryValidationError::InvalidHistoryErrors);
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
            if !item.matches_search_scope(source_id, since_ms) {
                return Err(HistoryValidationError::InvalidSearchItem);
            }
        }
        Ok(())
    }
}

fn normalized_since(value: Option<&serde_json::Value>) -> Option<serde_json::Value> {
    value.and_then(normalize_history_since)
}

impl ArticleSearchItem {
    /// Enforces the same source and publication filters as the indexed search.
    /// A returned article can retain additional source IDs beyond the filter.
    pub(crate) fn matches_search_scope(
        &self,
        source_id: Option<&str>,
        since_ms: Option<u64>,
    ) -> bool {
        if source_id.is_some_and(|source| !self.source_ids.iter().any(|id| id == source)) {
            return false;
        }
        let Some(since_ms) = since_ms else {
            return true;
        };
        self.published_at
            .as_ref()
            .and_then(published_at_milliseconds)
            .is_some_and(|published_at_ms| published_at_ms >= since_ms as f64)
    }

    pub(crate) fn validate(&self) -> Result<(), ()> {
        if !valid_archive_key(&self.article_key)
            || self.title.trim().is_empty()
            || self.title.encode_utf16().count() > MAX_TITLE_LENGTH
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
            || self.item.title.encode_utf16().count() > MAX_TITLE_LENGTH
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

fn published_at_milliseconds(value: &serde_json::Value) -> Option<f64> {
    match value {
        serde_json::Value::Number(number) => {
            let milliseconds = number.as_f64()?;
            (milliseconds.is_finite()
                && (1.0..=MAX_ARTICLE_MILLISECONDS as f64).contains(&milliseconds))
            .then_some(milliseconds)
        }
        serde_json::Value::String(_) => normalize_history_since(value)
            .and_then(|normalized| normalized.as_u64())
            .map(|milliseconds| milliseconds as f64),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryValidationError {
    SearchUnavailable,
    InvalidSearchEcho,
    InvalidSearchMeta,
    InvalidSearchMode,
    InvalidSearchItem,
    InvalidEventIdentity,
    IdentityChanged,
    InvalidEventMeta,
    InvalidEventRow,
    InvalidCursor,
    InvalidHistoryErrors,
}

fn valid_query(value: &str) -> bool {
    let units = value.encode_utf16().count();
    (1..=256).contains(&units)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.encode_utf16().count() <= 160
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
        && value.encode_utf16().count() <= 160
        && characters.all(|character| !character.is_control() && !character.is_whitespace())
}

fn valid_search_source_id(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && value.encode_utf16().count() <= MAX_ARTICLE_SEARCH_SOURCE_ID_LENGTH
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
    value.is_finite()
        && value.fract() == 0.0
        && value > 0.0
        && value <= MAX_ARTICLE_MILLISECONDS as f64
}

fn valid_article_milliseconds(value: u64) -> bool {
    (1..=MAX_ARTICLE_MILLISECONDS).contains(&value)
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
            let trimmed = value.trim();
            !trimmed.is_empty() && trimmed.encode_utf16().count() <= 128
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
        || value.encode_utf16().count() > MAX_URL_LENGTH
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
#[path = "history_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "history_timestamp_tests.rs"]
mod timestamp_tests;
