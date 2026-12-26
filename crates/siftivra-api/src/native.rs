//! Explicit blocking native HTTP(S) transport backed by ureq and rustls.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use url::Url;

use super::errors::{
    HttpTransport, NetworkErrorKind, RedirectFreeTransport, RequestError, ResponseError,
    TransportError, validate_request,
};
use super::protocol::{
    DEFAULT_REQUEST_TIMEOUT, DEFAULT_RESPONSE_BODY_LIMIT, HttpMethod, HttpRequest, HttpResponse,
    RequestId,
};
use super::service_retry::ServiceRetryDelays;

#[derive(Clone)]
struct ServiceRetryScope {
    endpoint: Option<String>,
    delays: ServiceRetryDelays,
}

impl ServiceRetryScope {
    fn endpoint_for(&self, request: &HttpRequest) -> Result<&str, RequestError> {
        let outside_scope = || RequestError::OutsideServiceScope {
            request_id: request.request_id,
        };
        let endpoint = self.endpoint.as_deref().ok_or_else(outside_scope)?;
        let base = Url::parse(endpoint).map_err(|_| outside_scope())?;
        let url = Url::parse(&request.url).map_err(|_| outside_scope())?;
        let base_path = base.path().trim_end_matches('/');
        let path = url.path();
        if !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
            || url.origin() != base.origin()
            || !(path == base_path
                || path
                    .strip_prefix(base_path)
                    .is_some_and(|rest| rest.starts_with('/')))
        {
            return Err(outside_scope());
        }
        Ok(endpoint)
    }
}

/// A blocking native HTTP(S) transport backed by `ureq` and rustls.
///
/// The adapter is explicit: constructing it does not perform network I/O.
/// Each request carries its [`RequestId`], and cancellation/fencing marks are
/// checked both before I/O and after the response body is read.  Clones share
/// those marks, which lets a scheduler reject a late response from a worker
/// thread without allowing the old response into application state.
#[derive(Clone)]
pub struct UreqTransport {
    agent: ureq::Agent,
    cancelled: Arc<Mutex<BTreeSet<RequestId>>>,
    fenced: Arc<Mutex<BTreeSet<RequestId>>>,
    response_body_limit: usize,
    follow_redirects: bool,
    service_retry: Option<ServiceRetryScope>,
}

impl fmt::Debug for UreqTransport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("UreqTransport")
            .field("response_body_limit", &self.response_body_limit)
            .field("follow_redirects", &self.follow_redirects)
            .finish_non_exhaustive()
    }
}

impl Default for UreqTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl UreqTransport {
    /// Creates a transport with the S1 timeout and response size defaults.
    pub fn new() -> Self {
        Self::with_timeout(DEFAULT_REQUEST_TIMEOUT)
    }

    /// Creates a transport with a custom end-to-end timeout.
    ///
    /// This constructor is useful for bounded local fixture tests. Production
    /// callers should normally use [`Self::new`].
    pub fn with_timeout(timeout: Duration) -> Self {
        let config = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(timeout))
            .build();
        Self {
            agent: ureq::Agent::new_with_config(config),
            cancelled: Arc::new(Mutex::new(BTreeSet::new())),
            fenced: Arc::new(Mutex::new(BTreeSet::new())),
            response_body_limit: DEFAULT_RESPONSE_BODY_LIMIT,
            follow_redirects: true,
            service_retry: None,
        }
    }

    /// Returns this transport with redirects disabled for ordinary requests.
    /// Clones retain the policy and share cancellation and fencing marks.
    pub fn without_redirects(mut self) -> Self {
        self.follow_redirects = false;
        self
    }

    /// Applies shared service delays to requests within this base URL. Requests
    /// outside the base are rejected and redirects are disabled for this adapter.
    /// An invalid base rejects every request before dispatch.
    pub fn with_service_retry_delays(mut self, endpoint: &str, delays: ServiceRetryDelays) -> Self {
        self.service_retry = Some(ServiceRetryScope {
            endpoint: crate::node_discovery::normalize_endpoint(endpoint).ok(),
            delays,
        });
        self
    }

    pub fn response_body_limit(&self) -> usize {
        self.response_body_limit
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

    pub fn cancel_request(&mut self, request_id: RequestId) {
        lock_set(&self.cancelled).insert(request_id);
    }

    pub fn fence_request(&mut self, request_id: RequestId) {
        lock_set(&self.fenced).insert(request_id);
    }

    pub fn is_cancelled(&self, request_id: RequestId) -> bool {
        lock_set(&self.cancelled).contains(&request_id)
    }

    fn rejection(&self, request_id: RequestId) -> Option<ResponseError> {
        if lock_set(&self.cancelled).contains(&request_id) {
            return Some(ResponseError::Cancelled { request_id });
        }
        if lock_set(&self.fenced).contains(&request_id) {
            return Some(ResponseError::Fenced { request_id });
        }
        None
    }

    fn send_inner(
        &self,
        request: HttpRequest,
        follow_redirects: bool,
        deadline: Option<Instant>,
    ) -> Result<HttpResponse, TransportError> {
        validate_request(&request)?;
        if let Some(error) = self.rejection(request.request_id) {
            return Err(error.into());
        }

        let limit = self.response_body_limit.min(request.max_response_bytes);
        let timeout = if let Some(deadline) = deadline {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .filter(|remaining| !remaining.is_zero())
                .ok_or(ResponseError::DeadlineElapsed {
                    request_id: request.request_id,
                })?;
            Some(
                self.agent
                    .config()
                    .timeouts()
                    .global
                    .map_or(remaining, |limit| limit.min(remaining)),
            )
        } else {
            None
        };
        let service = match &self.service_retry {
            Some(scope) => {
                let endpoint = scope.endpoint_for(&request)?;
                if let Some(remaining) = scope.delays.remaining(endpoint) {
                    return Err(ResponseError::RetryAfter {
                        request_id: request.request_id,
                        remaining,
                    }
                    .into());
                }
                Some((scope, endpoint))
            }
            None => None,
        };
        let follow_redirects = follow_redirects && service.is_none();
        let response = match match (request.method, follow_redirects) {
            (HttpMethod::Get, true) => self
                .agent
                .get(&request.url)
                .config()
                .timeout_per_call(timeout)
                .build()
                .call(),
            (HttpMethod::Post, true) => self
                .agent
                .post(&request.url)
                .config()
                .timeout_per_call(timeout)
                .build()
                .send(request.body.as_slice()),
            (HttpMethod::Get, false) => self
                .agent
                .get(&request.url)
                .config()
                .timeout_per_call(timeout)
                .max_redirects(0)
                .build()
                .call(),
            (HttpMethod::Post, false) => self
                .agent
                .post(&request.url)
                .config()
                .timeout_per_call(timeout)
                .max_redirects(0)
                .build()
                .send(request.body.as_slice()),
        } {
            Ok(response) => response,
            Err(error) => {
                if let Some(error) = self.rejection(request.request_id) {
                    return Err(error.into());
                }
                return Err(map_ureq_error(request.request_id, error));
            }
        };

        let status = response.status().as_u16();
        let retry_after = ureq::http::header::RETRY_AFTER;
        let omit_retry_after = matches!(status, 429 | 503)
            && response.headers().get_all(&retry_after).iter().count() != 1;
        let headers: std::collections::BTreeMap<String, String> = response
            .headers()
            .iter()
            .filter(|(name, _)| !omit_retry_after || *name != retry_after)
            .map(|(name, value)| {
                (
                    name.as_str().to_owned(),
                    String::from_utf8_lossy(value.as_bytes()).into_owned(),
                )
            })
            .collect();
        // Record service instructions as soon as headers arrive. A cancelled or
        // oversized body must not permit an immediate second request.
        if let Some((scope, endpoint)) = service {
            scope.delays.observe(endpoint, status, &headers);
        }
        if let Some(content_length) = response.body().content_length()
            && content_length > limit as u64
        {
            let actual = usize::try_from(content_length).unwrap_or(usize::MAX);
            if let Some(error) = self.rejection(request.request_id) {
                return Err(error.into());
            }
            return Err(ResponseError::BodyTooLarge {
                request_id: request.request_id,
                limit,
                actual,
            }
            .into());
        }

        let body_result = response
            .into_body()
            .with_config()
            .limit(limit as u64)
            .read_to_vec();
        if let Some(error) = self.rejection(request.request_id) {
            return Err(error.into());
        }
        let body = body_result.map_err(|error| map_body_error(request.request_id, limit, error))?;
        Ok(HttpResponse {
            request_id: request.request_id,
            status,
            headers,
            body,
        })
    }
}

impl HttpTransport for UreqTransport {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_inner(request, self.follow_redirects, None)
    }

    fn cancel(&mut self, request_id: RequestId) {
        self.cancel_request(request_id);
    }

    fn fence(&mut self, request_id: RequestId) {
        self.fence_request(request_id);
    }
}

impl RedirectFreeTransport for UreqTransport {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.send_inner(request, false, None)
    }

    fn send_without_redirects_until(
        &mut self,
        request: HttpRequest,
        deadline: Instant,
    ) -> Result<HttpResponse, TransportError> {
        self.send_inner(request, false, Some(deadline))
    }
}

fn lock_set(set: &Mutex<BTreeSet<RequestId>>) -> MutexGuard<'_, BTreeSet<RequestId>> {
    set.lock().unwrap_or_else(PoisonError::into_inner)
}

fn map_body_error(request_id: RequestId, limit: usize, error: ureq::Error) -> TransportError {
    if matches!(error, ureq::Error::BodyExceedsLimit(_)) {
        return ResponseError::BodyTooLarge {
            request_id,
            limit,
            actual: limit.saturating_add(1),
        }
        .into();
    }
    map_ureq_error(request_id, error)
}

fn map_ureq_error(request_id: RequestId, error: ureq::Error) -> TransportError {
    let kind = match error {
        ureq::Error::Timeout(_) => NetworkErrorKind::Timeout,
        ureq::Error::Io(error) => match error.kind() {
            std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => {
                NetworkErrorKind::Timeout
            }
            _ => NetworkErrorKind::Connection,
        },
        ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::ConnectProxyFailed(_) => NetworkErrorKind::Connection,
        ureq::Error::Protocol(_) | ureq::Error::LargeResponseHeader(_, _) => {
            NetworkErrorKind::Protocol
        }
        ureq::Error::Tls(_) | ureq::Error::TlsRequired => NetworkErrorKind::Tls,
        _ => NetworkErrorKind::Other,
    };
    ResponseError::Network { request_id, kind }.into()
}
