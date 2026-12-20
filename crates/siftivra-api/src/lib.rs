//! Transport ports and a deterministic LatestNews HTTP fixture.
//!
//! The crate deliberately has no network runtime dependency.  A native HTTP
//! implementation can implement [`HttpTransport`] later, while tests and
//! offline development use [`FixtureTransport`] with preconfigured responses.
#![forbid(unsafe_code)]

use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

use siftivra_contract::{
    BatchResponse, NodeResponse, SourceItemsResponse, SourcesResponse, ValidationError,
};

/// The response size limit from the S1 LatestNews contract.
pub const DEFAULT_RESPONSE_BODY_LIMIT: usize = 25 * 1024 * 1024;
/// The default origin used by the convenience fixture route helpers.
pub const FIXTURE_BASE_URL: &str = "https://fixture.test";
pub const NODE_PATH: &str = "/api/v1/node";
pub const SOURCES_PATH: &str = "/api/v1/sources";
pub const BATCH_PATH: &str = "/api/v1/sources/batch";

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

    const fn is_valid(self) -> bool {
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

/// Decodes and validates the `/api/v1/sources/batch` response.
pub fn decode_batch(response: impl Borrow<HttpResponse>) -> Result<BatchResponse, DecodeError> {
    decode_response(
        response.borrow(),
        |body| serde_json::from_slice(body),
        BatchResponse::validate,
    )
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
    validate(&value).map_err(|error| DecodeError::ContractViolation {
        request_id: response.request_id,
        error,
    })?;
    Ok(value)
}

/// A response stored in a fixture route before the request id is attached.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FixtureResponse {
    pub status: u16,
    pub headers: BTreeMap<String, String>,
    pub body: Vec<u8>,
}

impl FixtureResponse {
    pub fn new(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            headers: BTreeMap::new(),
            body: body.as_ref().to_vec(),
        }
    }

    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::new(200, body)
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }
}

/// Errors found before a transport can look up a route.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RequestError {
    InvalidRequestId { request_id: RequestId },
    InvalidUrl { url: String },
    InvalidResponseBodyLimit { limit: usize },
}

impl fmt::Display for RequestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequestId { request_id } => {
                write!(formatter, "request id {request_id} is reserved")
            }
            Self::InvalidUrl { url } => write!(formatter, "unsupported HTTP URL: {url}"),
            Self::InvalidResponseBodyLimit { limit } => {
                write!(
                    formatter,
                    "response body limit must be greater than zero: {limit}"
                )
            }
        }
    }
}

impl Error for RequestError {}

/// Errors encountered while resolving or delivering a response.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResponseError {
    UnknownUrl {
        request_id: RequestId,
        method: HttpMethod,
        url: String,
    },
    Cancelled {
        request_id: RequestId,
    },
    Fenced {
        request_id: RequestId,
    },
    BodyTooLarge {
        request_id: RequestId,
        limit: usize,
        actual: usize,
    },
}

impl fmt::Display for ResponseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownUrl {
                request_id,
                method,
                url,
            } => write!(
                formatter,
                "request {request_id} has no {method} fixture route: {url}"
            ),
            Self::Cancelled { request_id } => {
                write!(formatter, "request {request_id} was cancelled")
            }
            Self::Fenced { request_id } => write!(formatter, "request {request_id} was fenced"),
            Self::BodyTooLarge {
                request_id,
                limit,
                actual,
            } => write!(
                formatter,
                "request {request_id} response is {actual} bytes, over the {limit}-byte limit"
            ),
        }
    }
}

impl Error for ResponseError {}

/// The stable error boundary exposed by the transport port.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransportError {
    Request(RequestError),
    Response(ResponseError),
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Request(error) => error.fmt(formatter),
            Self::Response(error) => error.fmt(formatter),
        }
    }
}

impl Error for TransportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Request(error) => Some(error),
            Self::Response(error) => Some(error),
        }
    }
}

impl From<RequestError> for TransportError {
    fn from(error: RequestError) -> Self {
        Self::Request(error)
    }
}

impl From<ResponseError> for TransportError {
    fn from(error: ResponseError) -> Self {
        Self::Response(error)
    }
}

/// The dependency-free HTTP boundary used by the application layer.
pub trait HttpTransport {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError>;

    fn execute(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send(request)
    }

    /// Implementations may cancel an in-flight request.  The fixture records
    /// the id so a later completion cannot be consumed.
    fn cancel(&mut self, _request_id: RequestId) {}

    /// Implementations may fence a request after a newer generation wins.
    fn fence(&mut self, request_id: RequestId) {
        self.cancel(request_id);
    }
}

type RouteKey = (HttpMethod, String);

/// A deterministic route map for offline tests and development.
#[derive(Clone, Debug)]
pub struct FixtureTransport {
    base_url: String,
    routes: BTreeMap<RouteKey, FixtureResponse>,
    cancelled: BTreeSet<RequestId>,
    fenced: BTreeSet<RequestId>,
    response_body_limit: usize,
}

impl Default for FixtureTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl FixtureTransport {
    pub fn new() -> Self {
        Self {
            base_url: FIXTURE_BASE_URL.to_owned(),
            routes: BTreeMap::new(),
            cancelled: BTreeSet::new(),
            fenced: BTreeSet::new(),
            response_body_limit: DEFAULT_RESPONSE_BODY_LIMIT,
        }
    }

    pub fn with_base_url(base_url: impl Into<String>) -> Result<Self, RequestError> {
        let base_url = normalize_base_url(base_url.into())?;
        Ok(Self {
            base_url,
            ..Self::new()
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn with_response_body_limit(mut self, limit: usize) -> Result<Self, RequestError> {
        self.set_response_body_limit(limit)?;
        Ok(self)
    }

    pub fn set_response_body_limit(&mut self, limit: usize) -> Result<(), RequestError> {
        if limit == 0 {
            return Err(RequestError::InvalidResponseBodyLimit { limit });
        }
        self.response_body_limit = limit;
        Ok(())
    }

    /// Adds or replaces one exact method and URL route.
    pub fn route(
        mut self,
        method: HttpMethod,
        url: impl Into<String>,
        response: FixtureResponse,
    ) -> Self {
        self.routes.insert((method, url.into()), response);
        self
    }

    /// Adds or replaces one route while retaining a mutable fixture handle.
    pub fn insert_route(
        &mut self,
        method: HttpMethod,
        url: impl Into<String>,
        response: FixtureResponse,
    ) -> Option<FixtureResponse> {
        self.routes.insert((method, url.into()), response)
    }

    pub fn node(self, body: impl AsRef<[u8]>) -> Self {
        let url = self.endpoint_url(NODE_PATH);
        self.route(HttpMethod::Get, url, FixtureResponse::ok(body))
    }

    pub fn sources(self, body: impl AsRef<[u8]>) -> Self {
        let url = self.endpoint_url(SOURCES_PATH);
        self.route(HttpMethod::Get, url, FixtureResponse::ok(body))
    }

    pub fn items(self, source_id: &str, body: impl AsRef<[u8]>) -> Self {
        let url = self.items_url(source_id);
        self.route(HttpMethod::Get, url, FixtureResponse::ok(body))
    }

    pub fn batch(self, body: impl AsRef<[u8]>) -> Self {
        let url = self.endpoint_url(BATCH_PATH);
        self.route(HttpMethod::Post, url, FixtureResponse::ok(body))
    }

    pub fn node_url(&self) -> String {
        self.endpoint_url(NODE_PATH)
    }

    pub fn sources_url(&self) -> String {
        self.endpoint_url(SOURCES_PATH)
    }

    pub fn items_url(&self, source_id: &str) -> String {
        format!("{}/api/v1/sources/{source_id}/items", self.base_url)
    }

    pub fn batch_url(&self) -> String {
        self.endpoint_url(BATCH_PATH)
    }

    pub fn cancel_request(&mut self, request_id: RequestId) {
        self.cancelled.insert(request_id);
    }

    pub fn fence_request(&mut self, request_id: RequestId) {
        self.fenced.insert(request_id);
    }

    pub fn is_cancelled(&self, request_id: RequestId) -> bool {
        self.cancelled.contains(&request_id)
    }

    fn endpoint_url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn send_inner(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        validate_request(&request)?;
        if self.cancelled.contains(&request.request_id) {
            return Err(ResponseError::Cancelled {
                request_id: request.request_id,
            }
            .into());
        }
        if self.fenced.contains(&request.request_id) {
            return Err(ResponseError::Fenced {
                request_id: request.request_id,
            }
            .into());
        }

        let Some(fixture) = self.routes.get(&(request.method, request.url.clone())) else {
            return Err(ResponseError::UnknownUrl {
                request_id: request.request_id,
                method: request.method,
                url: request.url,
            }
            .into());
        };
        let limit = self.response_body_limit.min(request.max_response_bytes);
        if fixture.body.len() > limit {
            return Err(ResponseError::BodyTooLarge {
                request_id: request.request_id,
                limit,
                actual: fixture.body.len(),
            }
            .into());
        }
        Ok(HttpResponse {
            request_id: request.request_id,
            status: fixture.status,
            headers: fixture.headers.clone(),
            body: fixture.body.clone(),
        })
    }
}

impl HttpTransport for FixtureTransport {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_inner(request)
    }

    fn cancel(&mut self, request_id: RequestId) {
        self.cancel_request(request_id);
    }

    fn fence(&mut self, request_id: RequestId) {
        self.fence_request(request_id);
    }
}

fn validate_request(request: &HttpRequest) -> Result<(), RequestError> {
    if !request.request_id.is_valid() {
        return Err(RequestError::InvalidRequestId {
            request_id: request.request_id,
        });
    }
    if !valid_http_url(&request.url) {
        return Err(RequestError::InvalidUrl {
            url: request.url.clone(),
        });
    }
    if request.max_response_bytes == 0 {
        return Err(RequestError::InvalidResponseBodyLimit {
            limit: request.max_response_bytes,
        });
    }
    Ok(())
}

fn normalize_base_url(base_url: String) -> Result<String, RequestError> {
    let trimmed = base_url.trim_end_matches('/');
    if !valid_http_url(trimmed) || trimmed.contains('?') || trimmed.contains('#') {
        return Err(RequestError::InvalidUrl { url: base_url });
    }
    Ok(trimmed.to_owned())
}

fn valid_http_url(value: &str) -> bool {
    let Some((scheme, remainder)) = value.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    let Some(host) = remainder.split(['/', '?', '#']).next() else {
        return false;
    };
    !host.is_empty() && !value.chars().any(char::is_whitespace)
}
