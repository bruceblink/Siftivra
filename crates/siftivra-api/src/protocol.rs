//! Request/response types and the validated JSON decode boundary.

use std::borrow::Borrow;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::time::Duration;

use siftivra_contract::{
    ArticleEventPage, ArticleEventRequest, ArticleEventResponse, ArticleSearchPage,
    ArticleSearchRequest, ArticleSearchResponse, BatchResponse, HistoryValidationError,
    NodeResponse, SourceBatchRequest, SourceItemsRequest, SourceItemsResponse, SourcesResponse,
    ValidationError, project_article_event_page, project_article_search_page,
};

/// The response size limit from the S1 LatestNews contract.
pub const DEFAULT_RESPONSE_BODY_LIMIT: usize = 25 * 1024 * 1024;
/// The default end-to-end request budget for the native transport.
pub const DEFAULT_REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// The default origin used by the convenience fixture route helpers.
pub const FIXTURE_BASE_URL: &str = "https://fixture.test";
pub const NODE_PATH: &str = "/api/v1/node";
pub const SOURCES_PATH: &str = "/api/v1/sources";
pub const BATCH_PATH: &str = "/api/v1/sources/batch";
pub const ARTICLE_SEARCH_PATH: &str = "/api/v1/articles/search";
pub const EVENTS_PATH: &str = "/api/v1/events";

/// A request identity is carried through the adapter so a caller can fence a
/// late response before it changes application state.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RequestId(u64);

impl RequestId {
    /// Creates an id.  Zero is reserved as an invalid, unissued id.
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub(crate) const fn is_valid(self) -> bool {
        self.0 != 0
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// HTTP verbs needed by the read-only LatestNews endpoints.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum HttpMethod {
    Get,
    Post,
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Get => "GET",
            Self::Post => "POST",
        })
    }
}

/// A request handed to an [`HttpTransport`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpRequest {
    pub request_id: RequestId,
    pub method: HttpMethod,
    pub url: String,
    pub body: Vec<u8>,
    /// The caller's upper bound for the response body.
    pub max_response_bytes: usize,
}

impl HttpRequest {
    pub fn new(request_id: RequestId, method: HttpMethod, url: impl Into<String>) -> Self {
        Self {
            request_id,
            method,
            url: url.into(),
            body: Vec::new(),
            max_response_bytes: DEFAULT_RESPONSE_BODY_LIMIT,
        }
    }

    pub fn get(request_id: RequestId, url: impl Into<String>) -> Self {
        Self::new(request_id, HttpMethod::Get, url)
    }

    pub fn post(request_id: RequestId, url: impl Into<String>, body: impl AsRef<[u8]>) -> Self {
        Self::new(request_id, HttpMethod::Post, url).with_body(body)
    }

    pub fn with_body(mut self, body: impl AsRef<[u8]>) -> Self {
        self.body = body.as_ref().to_vec();
        self
    }

    pub fn with_max_response_bytes(mut self, limit: usize) -> Self {
        self.max_response_bytes = limit;
        self
    }
}

/// A response returned by an [`HttpTransport`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HttpResponse {
    pub request_id: RequestId,
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Errors returned when a transport response cannot become a validated DTO.
///
/// The response body is parsed and validated in one boundary. Callers only
/// receive a contract DTO after both checks succeed, so malformed or
/// semantically invalid wire data cannot be passed to the application layer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecodeError {
    UnexpectedStatus {
        request_id: RequestId,
        status: u16,
    },
    EmptyBody {
        request_id: RequestId,
    },
    BodyTooLarge {
        request_id: RequestId,
        limit: usize,
        actual: usize,
    },
    InvalidJson {
        request_id: RequestId,
        message: String,
    },
    ContractViolation {
        request_id: RequestId,
        error: ValidationError,
    },
    HistoryContractViolation {
        request_id: RequestId,
        error: HistoryValidationError,
    },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedStatus { request_id, status } => write!(
                formatter,
                "request {request_id} returned HTTP {status}; expected a 2xx response"
            ),
            Self::EmptyBody { request_id } => {
                write!(
                    formatter,
                    "request {request_id} returned an empty response body"
                )
            }
            Self::BodyTooLarge {
                request_id,
                limit,
                actual,
            } => write!(
                formatter,
                "request {request_id} response is {actual} bytes, over the {limit}-byte decode limit"
            ),
            Self::InvalidJson {
                request_id,
                message,
            } => write!(
                formatter,
                "request {request_id} returned invalid JSON: {message}"
            ),
            Self::ContractViolation { request_id, error } => write!(
                formatter,
                "request {request_id} returned data that violates the wire contract: {error:?}"
            ),
            Self::HistoryContractViolation { request_id, error } => write!(
                formatter,
                "request {request_id} returned data that violates the history contract: {error:?}"
            ),
        }
    }
}

impl Error for DecodeError {}

/// Decodes and validates the `/api/v1/node` response.
pub fn decode_node(response: impl Borrow<HttpResponse>) -> Result<NodeResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        NodeResponse::validate,
    )
}

/// Decodes and validates the `/api/v1/sources` response.
pub fn decode_sources(response: impl Borrow<HttpResponse>) -> Result<SourcesResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        SourcesResponse::validate,
    )
}

/// Decodes and validates one `/api/v1/sources/{id}/items` response.
pub fn decode_source_items(
    response: impl Borrow<HttpResponse>,
) -> Result<SourceItemsResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        SourceItemsResponse::validate,
    )
}

/// Decodes a source-items response and validates its caller-owned echo.
pub fn decode_source_items_for_request(
    response: impl Borrow<HttpResponse>,
    request: &SourceItemsRequest,
) -> Result<SourceItemsResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        |value: &SourceItemsResponse| value.validate_for_request(request),
    )
}

/// Decodes and validates the `/api/v1/sources/batch` response.
pub fn decode_batch(response: impl Borrow<HttpResponse>) -> Result<BatchResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        BatchResponse::validate,
    )
}

/// Decodes a batch response and validates its caller-owned filter echo.
pub fn decode_batch_for_request(
    response: impl Borrow<HttpResponse>,
    request: &SourceBatchRequest,
) -> Result<BatchResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        |value: &BatchResponse| value.validate_for_request(request),
    )
}

/// Decodes and validates an article search response against the request echo.
pub fn decode_article_search(
    response: impl Borrow<HttpResponse>,
    request: &ArticleSearchRequest,
) -> Result<ArticleSearchResponse, DecodeError> {
    decode_response_with(
        response.borrow(),
        |body| serde_json::from_slice(body),
        |value: &ArticleSearchResponse| value.validate(request),
        |request_id, error| DecodeError::HistoryContractViolation { request_id, error },
    )
}

/// Decodes a search envelope and projects malformed rows without losing valid
/// siblings. The raw envelope and request echo must pass before projection.
pub fn decode_article_search_page(
    response: impl Borrow<HttpResponse>,
    request: &ArticleSearchRequest,
) -> Result<ArticleSearchPage, DecodeError> {
    let response = response.borrow();
    let value = decode_response_with(
        response,
        |body| serde_json::from_slice(body),
        |_: &serde_json::Value| Ok::<(), HistoryValidationError>(()),
        |request_id, error| DecodeError::HistoryContractViolation { request_id, error },
    )?;
    project_article_search_page(value, request).map_err(|error| {
        DecodeError::HistoryContractViolation {
            request_id: response.request_id,
            error,
        }
    })
}

/// Decodes and validates one registered-event page against the request identity.
pub fn decode_article_event(
    response: impl Borrow<HttpResponse>,
    request: &ArticleEventRequest,
) -> Result<ArticleEventResponse, DecodeError> {
    decode_response_with(
        response.borrow(),
        |body| serde_json::from_slice(body),
        |value: &ArticleEventResponse| value.validate(request),
        |request_id, error| DecodeError::HistoryContractViolation { request_id, error },
    )
}

/// Decodes an event envelope and projects malformed rows without losing its
/// validated raw count, article keys, or next cursor.
pub fn decode_article_event_page(
    response: impl Borrow<HttpResponse>,
    request: &ArticleEventRequest,
) -> Result<ArticleEventPage, DecodeError> {
    let response = response.borrow();
    let value = decode_response_with(
        response,
        |body| serde_json::from_slice(body),
        |_: &serde_json::Value| Ok::<(), HistoryValidationError>(()),
        |request_id, error| DecodeError::HistoryContractViolation { request_id, error },
    )?;
    project_article_event_page(value, request).map_err(|error| {
        DecodeError::HistoryContractViolation {
            request_id: response.request_id,
            error,
        }
    })
}

fn decode_response<T, Decode, Validate>(
    response: &HttpResponse,
    decode: Decode,
    validate: Validate,
) -> Result<T, DecodeError>
where
    Decode: FnOnce(&[u8]) -> Result<T, serde_json::Error>,
    Validate: FnOnce(&T) -> Result<(), ValidationError>,
{
    decode_response_with(response, decode, validate, |request_id, error| {
        DecodeError::ContractViolation { request_id, error }
    })
}

fn decode_response_with<T, Decode, Validate, ContractError, MapError>(
    response: &HttpResponse,
    decode: Decode,
    validate: Validate,
    map_error: MapError,
) -> Result<T, DecodeError>
where
    Decode: FnOnce(&[u8]) -> Result<T, serde_json::Error>,
    Validate: FnOnce(&T) -> Result<(), ContractError>,
    MapError: FnOnce(RequestId, ContractError) -> DecodeError,
{
    if !response.is_success() {
        return Err(DecodeError::UnexpectedStatus {
            request_id: response.request_id,
            status: response.status,
        });
    }
    if response.body.is_empty() {
        return Err(DecodeError::EmptyBody {
            request_id: response.request_id,
        });
    }
    if response.body.len() > DEFAULT_RESPONSE_BODY_LIMIT {
        return Err(DecodeError::BodyTooLarge {
            request_id: response.request_id,
            limit: DEFAULT_RESPONSE_BODY_LIMIT,
            actual: response.body.len(),
        });
    }

    let value = decode(&response.body).map_err(|error| DecodeError::InvalidJson {
        request_id: response.request_id,
        message: error.to_string(),
    })?;
    validate(&value).map_err(|error| map_error(response.request_id, error))?;
    Ok(value)
}
