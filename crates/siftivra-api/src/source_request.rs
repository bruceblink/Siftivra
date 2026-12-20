//! Read-only request builders for the LatestNews source endpoints.
//!
//! The builders validate caller-owned selectors once, normalize `since` using
//! the shared contract rule, and construct bounded GET/POST requests. They do
//! not perform network I/O or add credentials.

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

use serde_json::{Map, Value};
use siftivra_contract::{SourceBatchRequest, SourceItemsRequest, normalize_history_since};

use crate::history_request::{normalize_base_url, percent_encode};
use crate::protocol::{BATCH_PATH, HttpRequest, RequestId, SOURCES_PATH};

const MAX_SOURCE_SELECTOR_LENGTH: usize = 128;
const MAX_SOURCE_SELECTOR_COUNT: usize = 100;
const MAX_SOURCE_BATCH_BODY_BYTES: usize = 512 * 1024;

/// Validation failures for source endpoint request construction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceRequestError {
    InvalidRequestId,
    InvalidBaseUrl,
    InvalidSourceId,
    InvalidSelector,
    InvalidSelectorCount,
    MissingSelector,
    InvalidLimit,
    InvalidSince,
    BodyTooLarge,
    Encode,
}

impl fmt::Display for SourceRequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidRequestId => "source request id is reserved",
            Self::InvalidBaseUrl => "source base URL must be an HTTP(S) origin",
            Self::InvalidSourceId => "source id is invalid",
            Self::InvalidSelector => "source selector is invalid",
            Self::InvalidSelectorCount => "source selector count is over the limit",
            Self::MissingSelector => "at least one source selector is required",
            Self::InvalidLimit => "source request limit must be between 1 and 100",
            Self::InvalidSince => "source request since value is invalid",
            Self::BodyTooLarge => "source batch request body is over the limit",
            Self::Encode => "source batch request could not be encoded",
        })
    }
}

impl Error for SourceRequestError {}

/// Builds a read-only `/api/v1/sources/{id}/items` request.
pub fn build_source_items_request(
    request_id: RequestId,
    base_url: &str,
    request: &SourceItemsRequest,
) -> Result<HttpRequest, SourceRequestError> {
    valid_request_id(request_id)?;
    let base_url = normalize_base_url(base_url).map_err(|_| SourceRequestError::InvalidBaseUrl)?;
    let source_id = normalize_source_id(&request.expected_source_id)?;
    let limit = normalize_limit(request.limit)?;
    let since = normalize_since(request.since.as_ref())?;

    let mut query = Vec::new();
    if request.latest {
        query.push("latest=true".to_owned());
    }
    if let Some(limit) = limit {
        query.push(format!("limit={limit}"));
    }
    if let Some(since) = since {
        query.push(format!("since={}", percent_encode(&since.to_string())));
    }
    let mut url = format!(
        "{base_url}{SOURCES_PATH}/{}/items",
        percent_encode(&source_id)
    );
    if !query.is_empty() {
        url.push('?');
        url.push_str(&query.join("&"));
    }
    Ok(HttpRequest::get(request_id, url))
}

/// Builds a read-only `/api/v1/sources/batch` request.
pub fn build_source_batch_request(
    request_id: RequestId,
    base_url: &str,
    request: &SourceBatchRequest,
) -> Result<HttpRequest, SourceRequestError> {
    valid_request_id(request_id)?;
    let base_url = normalize_base_url(base_url).map_err(|_| SourceRequestError::InvalidBaseUrl)?;
    let source_ids = normalize_source_ids(&request.source_ids)?;
    let columns = normalize_selectors(&request.columns)?;
    let types = normalize_selectors(&request.types)?;
    if source_ids.is_empty() && columns.is_empty() && types.is_empty() {
        return Err(SourceRequestError::MissingSelector);
    }
    let limit = normalize_limit(request.limit)?;
    let since = normalize_since(request.since.as_ref())?;

    let mut payload = Map::new();
    if !source_ids.is_empty() {
        payload.insert(
            "sources".to_owned(),
            Value::Array(source_ids.into_iter().map(Value::String).collect()),
        );
    }
    if !columns.is_empty() {
        payload.insert(
            "column".to_owned(),
            Value::Array(columns.into_iter().map(Value::String).collect()),
        );
    }
    if !types.is_empty() {
        payload.insert(
            "type".to_owned(),
            Value::Array(types.into_iter().map(Value::String).collect()),
        );
    }
    if let Some(limit) = limit {
        payload.insert("limit".to_owned(), Value::from(limit));
    }
    if let Some(since) = since {
        payload.insert("since".to_owned(), Value::from(since));
    }
    if request.latest {
        payload.insert("latest".to_owned(), Value::Bool(true));
    }
    let body =
        serde_json::to_vec(&Value::Object(payload)).map_err(|_| SourceRequestError::Encode)?;
    if body.len() > MAX_SOURCE_BATCH_BODY_BYTES {
        return Err(SourceRequestError::BodyTooLarge);
    }
    Ok(HttpRequest::post(
        request_id,
        format!("{base_url}{BATCH_PATH}"),
        body,
    ))
}

fn valid_request_id(request_id: RequestId) -> Result<(), SourceRequestError> {
    request_id
        .is_valid()
        .then_some(())
        .ok_or(SourceRequestError::InvalidRequestId)
}

fn normalize_source_id(value: &str) -> Result<String, SourceRequestError> {
    let value = value.trim();
    if !valid_source_id(value) {
        return Err(SourceRequestError::InvalidSourceId);
    }
    Ok(value.to_owned())
}

fn normalize_source_ids(values: &[String]) -> Result<Vec<String>, SourceRequestError> {
    if values.len() > MAX_SOURCE_SELECTOR_COUNT {
        return Err(SourceRequestError::InvalidSelectorCount);
    }
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::with_capacity(values.len());
    for value in values {
        let value = normalize_source_id(value)?;
        if !seen.insert(value.clone()) {
            return Err(SourceRequestError::InvalidSourceId);
        }
        normalized.push(value);
    }
    Ok(normalized)
}

fn normalize_selectors(values: &[String]) -> Result<Vec<String>, SourceRequestError> {
    if values.len() > MAX_SOURCE_SELECTOR_COUNT {
        return Err(SourceRequestError::InvalidSelectorCount);
    }
    let mut normalized = Vec::with_capacity(values.len());
    for value in values {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if value.encode_utf16().count() > MAX_SOURCE_SELECTOR_LENGTH {
            return Err(SourceRequestError::InvalidSelector);
        }
        normalized.push(value.to_owned());
    }
    Ok(normalized)
}

fn normalize_limit(limit: Option<usize>) -> Result<Option<usize>, SourceRequestError> {
    limit
        .map(|limit| {
            (1..=100)
                .contains(&limit)
                .then_some(limit)
                .ok_or(SourceRequestError::InvalidLimit)
        })
        .transpose()
}

fn normalize_since(since: Option<&Value>) -> Result<Option<u64>, SourceRequestError> {
    since
        .map(|value| {
            normalize_history_since(value)
                .and_then(|value| value.as_u64())
                .ok_or(SourceRequestError::InvalidSince)
        })
        .transpose()
}

fn valid_source_id(value: &str) -> bool {
    let mut characters = value.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphanumeric())
        && value.encode_utf16().count() <= MAX_SOURCE_SELECTOR_LENGTH
        && characters.all(|character| !character.is_control() && !character.is_whitespace())
}
