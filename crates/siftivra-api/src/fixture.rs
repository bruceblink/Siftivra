//! Deterministic in-memory HTTP routes used by offline tests and development.

use std::collections::{BTreeMap, BTreeSet};

use super::errors::{
    HttpTransport, RedirectFreeTransport, RequestError, ResponseError, TransportError,
    normalize_base_url, validate_request,
};
use super::protocol::{
    BATCH_PATH, DEFAULT_RESPONSE_BODY_LIMIT, FIXTURE_BASE_URL, HttpMethod, HttpRequest,
    HttpResponse, NODE_PATH, RequestId, SOURCES_PATH,
};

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

impl RedirectFreeTransport for FixtureTransport {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.send_inner(request)
    }
}
