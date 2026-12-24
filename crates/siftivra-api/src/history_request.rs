//! Read-only request builders for the S2 history endpoints.
//!
//! The builders only validate caller-owned request values and construct a
//! [`HttpRequest`].  They do not perform network I/O and never put a request
//! body, credentials, or response data into the generated request.

use std::error::Error;
use std::fmt;

use siftivra_contract::{
    ARCHIVE_EVENT_PAGE_LIMIT, ArticleEventRequest, ArticleSearchRequest,
    MAX_ARTICLE_SEARCH_SOURCE_ID_LENGTH, history_since_wire_value,
};

use super::protocol::{ARTICLE_SEARCH_PATH, EVENTS_PATH, HttpRequest, RequestId};

/// Validation failures for history request construction.
///
/// The variants intentionally carry no input values.  This keeps malformed
/// URLs, cursors, and wire values out of logs when a caller reports the error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryRequestError {
    InvalidRequestId,
    InvalidBaseUrl,
    InvalidQuery,
    InvalidLimit,
    InvalidSourceId,
    InvalidSince,
    InvalidEventId,
    InvalidCursor,
}

impl fmt::Display for HistoryRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRequestId => "history request id is reserved",
            Self::InvalidBaseUrl => "history base URL must be an HTTP(S) origin",
            Self::InvalidQuery => "history search query is invalid",
            Self::InvalidLimit => "history search limit must be between 1 and 100",
            Self::InvalidSourceId => "history source id is invalid",
            Self::InvalidSince => "history since value must be a string or number",
            Self::InvalidEventId => "history event id is invalid",
            Self::InvalidCursor => "history cursor is invalid",
        })
    }
}

impl Error for HistoryRequestError {}

/// Builds a read-only article search request.
pub fn build_article_search_request(
    request_id: RequestId,
    base_url: &str,
    request: &ArticleSearchRequest,
) -> Result<HttpRequest, HistoryRequestError> {
    valid_request_id(request_id)?;
    let base_url = normalize_base_url(base_url)?;
    let query = request.query.trim();
    if !valid_query(query) {
        return Err(HistoryRequestError::InvalidQuery);
    }
    if !(1..=100).contains(&request.limit) {
        return Err(HistoryRequestError::InvalidLimit);
    }

    let mut url = format!(
        "{base_url}{ARTICLE_SEARCH_PATH}?q={}&limit={}",
        percent_encode(query),
        request.limit
    );
    if let Some(source_id) = request.source_id.as_deref() {
        let source_id = source_id.trim();
        if !valid_source_id(source_id) {
            return Err(HistoryRequestError::InvalidSourceId);
        }
        url.push_str("&source=");
        url.push_str(&percent_encode(source_id));
    }
    if let Some(since) = request.since.as_ref() {
        let since = history_since_wire_value(since).ok_or(HistoryRequestError::InvalidSince)?;
        let since = wire_since_parameter(since).ok_or(HistoryRequestError::InvalidSince)?;
        url.push_str("&since=");
        url.push_str(&percent_encode(&since));
    }
    Ok(HttpRequest::get(request_id, url))
}

/// Converts a validated wire value to the text accepted by a GET query.
pub(crate) fn wire_since_parameter(value: serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(value) => Some(value),
        serde_json::Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

/// Builds a read-only registered-event page request.
pub fn build_article_event_request(
    request_id: RequestId,
    base_url: &str,
    request: &ArticleEventRequest,
) -> Result<HttpRequest, HistoryRequestError> {
    valid_request_id(request_id)?;
    let base_url = normalize_base_url(base_url)?;
    if !valid_event_id(&request.event_id) {
        return Err(HistoryRequestError::InvalidEventId);
    }
    if let Some(after) = request.after.as_deref()
        && !valid_archive_key(after)
    {
        return Err(HistoryRequestError::InvalidCursor);
    }

    let mut url = format!(
        "{base_url}{EVENTS_PATH}/{}?limit={ARCHIVE_EVENT_PAGE_LIMIT}",
        percent_encode(&request.event_id)
    );
    if let Some(after) = request.after.as_deref() {
        url.push_str("&after=");
        url.push_str(&percent_encode(after));
    }
    Ok(HttpRequest::get(request_id, url))
}

fn valid_request_id(request_id: RequestId) -> Result<(), HistoryRequestError> {
    request_id
        .is_valid()
        .then_some(())
        .ok_or(HistoryRequestError::InvalidRequestId)
}

pub(crate) fn normalize_base_url(value: &str) -> Result<String, HistoryRequestError> {
    let trimmed = value.trim_end_matches('/');
    let Some((scheme, remainder)) = trimmed.split_once("://") else {
        return Err(HistoryRequestError::InvalidBaseUrl);
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || remainder.is_empty()
        || remainder.chars().any(char::is_control)
        || remainder.chars().any(char::is_whitespace)
        || remainder.contains(['?', '#', '\\', '@'])
    {
        return Err(HistoryRequestError::InvalidBaseUrl);
    }
    let authority = remainder.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority == "." || authority == ".." {
        return Err(HistoryRequestError::InvalidBaseUrl);
    }
    Ok(trimmed.to_owned())
}

fn valid_query(value: &str) -> bool {
    let units = value.encode_utf16().count();
    (1..=256).contains(&units) && !value.chars().any(char::is_control)
}

fn valid_source_id(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && value.encode_utf16().count() <= MAX_ARTICLE_SEARCH_SOURCE_ID_LENGTH
        && characters.all(|character| !character.is_control() && !character.is_whitespace())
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

pub(crate) fn percent_encode(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut encoded = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(*byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(*byte as char);
        } else {
            encoded.push('%');
            encoded.push(HEX[(byte >> 4) as usize] as char);
            encoded.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    encoded
}
