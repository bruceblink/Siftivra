//! Bounded native HTTP transport for the policy-only crawler adapter.
//!
//! The transport is deliberately separate from `siftivra-crawler`: parser and
//! policy code remain usable in tests and non-native hosts without opening
//! sockets. A caller supplies an already approved `CrawlerEndpoint`; this
//! crate performs only read-only GET requests and returns a
//! `CrawlerHttpResponse` for `siftivra_crawler::apply_response`.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use siftivra_crawler::{
    CrawlerEndpoint, CrawlerHttpResponse, CrawlerResponseHeaders, RedirectHop, RedirectRejection,
    ResponseValidators, TransportStatus,
};

const MAX_REDIRECTS: usize = 10;
const MAX_HEADER_VALUE_UTF16: usize = 4_096;

/// An opaque caller-owned request identity used for cancellation and fencing.
pub type CrawlerRequestId = u64;

mod preview;
pub use preview::{
    ConfirmationError, FeedPreview, NativePreview, PreviewReply, PreviewSlot, PreviewTicket,
    SaveError,
};
mod runtime;
pub use runtime::{CrawlerRuntime, RuntimeError};

#[cfg(test)]
mod runtime_tests;

/// A native read-only transport backed by `ureq` and rustls.
///
/// Construction performs no network I/O. Cancellation and fencing marks are
/// shared by clones and are consumed when a matching request observes them.
/// A mark observed after a blocking socket read returns a cancelled response;
/// it cannot interrupt a socket that is currently blocked inside `ureq`.
#[derive(Clone)]
pub struct CrawlerTransport {
    cancelled: Arc<Mutex<BTreeSet<CrawlerRequestId>>>,
    fenced: Arc<Mutex<BTreeSet<CrawlerRequestId>>>,
}

impl fmt::Debug for CrawlerTransport {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CrawlerTransport")
            .finish_non_exhaustive()
    }
}

impl Default for CrawlerTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl CrawlerTransport {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(Mutex::new(BTreeSet::new())),
            fenced: Arc::new(Mutex::new(BTreeSet::new())),
        }
    }

    /// Marks a request as cancelled. The mark is consumed by the next fetch
    /// with the same request ID that observes it.
    pub fn cancel(&self, request_id: CrawlerRequestId) {
        lock_set(&self.cancelled).insert(request_id);
    }

    /// Marks a request as superseded. Fencing has the same transport result as
    /// cancellation so the caller cannot write a late response to state.
    pub fn fence(&self, request_id: CrawlerRequestId) {
        lock_set(&self.fenced).insert(request_id);
    }

    /// Executes one bounded GET and returns a response suitable for
    /// `siftivra_crawler::apply_response`.
    ///
    /// Redirect policy failures and response body limit failures are returned
    /// as `TransportError` before an unsafe or unbounded response can reach the
    /// crawler state machine. Timeout, cancellation, and connection failures
    /// are represented as `CrawlerHttpResponse::transport_failure` values so
    /// callers can keep the previous batch and cursor unchanged.
    pub fn fetch(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        if let Some(request_id) = request_id
            && let Some(status) = self.take_rejection(request_id)
        {
            return Ok(CrawlerHttpResponse::transport_failure(status));
        }
        validate_validators(validators)?;
        endpoint
            .validate_redirect_url(&endpoint.url)
            .map_err(TransportError::RedirectRejected)?;

        self.fetch_validated(
            request_id,
            &endpoint.url,
            &endpoint.request_policy,
            validators,
            Some(endpoint),
        )
    }

    /// Explicit preview only. Run off the UI thread with a unique request ID.
    /// No validator, redirect follow-up, scheduler or persisted state.
    pub fn preview_feed_once(
        &self,
        request_id: CrawlerRequestId,
        registry: &siftivra_crawler::SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<siftivra_crawler::CrawlerOutcome, RuntimeError> {
        self.preview_for_confirmation(request_id, registry, source_id, endpoint_id, now_millis)
            .map(FeedPreview::into_outcome)
    }

    /// Read once on a worker; retain the result only for the active request.
    pub fn preview_for_confirmation(
        &self,
        request_id: CrawlerRequestId,
        registry: &siftivra_crawler::SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<FeedPreview, RuntimeError> {
        FeedPreview::read(
            registry,
            source_id,
            endpoint_id,
            now_millis,
            |url, policy| {
                self.fetch_validated(
                    Some(request_id),
                    url,
                    policy,
                    &ResponseValidators::default(),
                    None,
                )
                .map_err(RuntimeError::Transport)
            },
        )
    }

    fn fetch_validated(
        &self,
        request_id: Option<CrawlerRequestId>,
        url: &str,
        policy: &siftivra_crawler::CrawlerRequestPolicy,
        validators: &ResponseValidators,
        redirect_endpoint: Option<&CrawlerEndpoint>,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .https_only(true)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(policy.deadline))
            .build()
            .into();

        let limit = policy.max_response_bytes;
        let mut current_url = url.to_owned();
        let mut redirects = Vec::new();
        for _ in 0..=MAX_REDIRECTS {
            if let Some(request_id) = request_id
                && let Some(status) = self.take_rejection(request_id)
            {
                return Ok(CrawlerHttpResponse::transport_failure(status));
            }

            let mut request = agent.get(&current_url);
            if let Some(etag) = &validators.etag {
                request = request.header("If-None-Match", etag);
            }
            if let Some(last_modified) = &validators.last_modified {
                request = request.header("If-Modified-Since", last_modified);
            }
            let response = match request.call() {
                Ok(response) => response,
                Err(error) => {
                    return Ok(CrawlerHttpResponse::transport_failure(map_error(error)));
                }
            };
            if let Some(request_id) = request_id
                && let Some(status) = self.take_rejection(request_id)
            {
                return Ok(CrawlerHttpResponse::transport_failure(status));
            }

            let status = response.status().as_u16();
            if is_redirect(status) {
                let endpoint =
                    redirect_endpoint.ok_or(TransportError::RedirectLimitExceeded { max: 0 })?;
                let location = bounded_header(&response, "location")
                    .ok_or(TransportError::MissingLocation { status })?;
                let target = resolve_location(&current_url, &location)?;
                endpoint
                    .validate_redirect_url(target.as_str())
                    .map_err(TransportError::RedirectRejected)?;
                if redirects.len() >= MAX_REDIRECTS {
                    return Err(TransportError::RedirectLimitExceeded { max: MAX_REDIRECTS });
                }
                redirects.push(RedirectHop::new(status, target.as_str()));
                current_url = target.into();
                continue;
            }

            // Retry-After is a single-valued field. Ambiguous repeated values
            // must not determine when another request is allowed.
            let headers = CrawlerResponseHeaders {
                etag: bounded_header(&response, "etag"),
                last_modified: bounded_header(&response, "last-modified"),
                retry_after: unique_bounded_header(&response, "retry-after"),
            };
            if response
                .body()
                .content_length()
                .is_some_and(|length| length > limit as u64)
            {
                return Err(TransportError::BodyTooLarge { max: limit });
            }
            let body = match response
                .into_body()
                .with_config()
                .limit(limit as u64)
                .read_to_vec()
            {
                Ok(body) => body,
                Err(ureq::Error::BodyExceedsLimit(_)) => {
                    return Err(TransportError::BodyTooLarge { max: limit });
                }
                Err(error) => {
                    return Ok(CrawlerHttpResponse::transport_failure(map_error(error)));
                }
            };
            if let Some(request_id) = request_id
                && let Some(status) = self.take_rejection(request_id)
            {
                return Ok(CrawlerHttpResponse::transport_failure(status));
            }
            return Ok(CrawlerHttpResponse {
                transport: TransportStatus::Complete,
                status: Some(status),
                final_url: Some(current_url),
                redirects,
                headers,
                body,
            });
        }
        Err(TransportError::RedirectLimitExceeded { max: MAX_REDIRECTS })
    }

    fn take_rejection(&self, request_id: CrawlerRequestId) -> Option<TransportStatus> {
        if lock_set(&self.cancelled).remove(&request_id) {
            return Some(TransportStatus::Cancelled);
        }
        if lock_set(&self.fenced).remove(&request_id) {
            return Some(TransportStatus::Cancelled);
        }
        None
    }
}

/// Read-only GET boundary used by the crawler runtime.
///
/// Implementations receive only a validated endpoint and conditional
/// validators. They do not receive credentials, a method selector, or a raw
/// URL argument. Responses must respect the endpoint deadline and body limit.
pub trait CrawlerGet: fmt::Debug + Send + Sync {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError>;

    fn cancel(&self, request_id: CrawlerRequestId);

    fn fence(&self, request_id: CrawlerRequestId);
}

impl CrawlerGet for CrawlerTransport {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.fetch(request_id, endpoint, validators)
    }

    fn cancel(&self, request_id: CrawlerRequestId) {
        CrawlerTransport::cancel(self, request_id);
    }

    fn fence(&self, request_id: CrawlerRequestId) {
        CrawlerTransport::fence(self, request_id);
    }
}

fn lock_set(set: &Mutex<BTreeSet<CrawlerRequestId>>) -> MutexGuard<'_, BTreeSet<CrawlerRequestId>> {
    set.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_redirect(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn resolve_location(current: &str, location: &str) -> Result<url::Url, TransportError> {
    let current = url::Url::parse(current).map_err(|_| TransportError::InvalidUrl)?;
    current
        .join(location)
        .map_err(|_| TransportError::InvalidUrl)
}

fn bounded_header(response: &ureq::http::Response<ureq::Body>, name: &str) -> Option<String> {
    let value = response.headers().get(name)?.to_str().ok()?;
    if value.encode_utf16().count() > MAX_HEADER_VALUE_UTF16
        || value.chars().any(|character| character.is_control())
    {
        return None;
    }
    Some(value.to_owned())
}

// Retry-After is a single-valued field. Ambiguous repeated values must not
// determine when another request is allowed.
fn unique_bounded_header(
    response: &ureq::http::Response<ureq::Body>,
    name: &str,
) -> Option<String> {
    if response.headers().get_all(name).iter().count() != 1 {
        return None;
    }
    bounded_header(response, name)
}

fn validate_validators(validators: &ResponseValidators) -> Result<(), TransportError> {
    for value in [&validators.etag, &validators.last_modified]
        .into_iter()
        .flatten()
    {
        if value.encode_utf16().count() > MAX_HEADER_VALUE_UTF16
            || value.chars().any(|character| character.is_control())
        {
            return Err(TransportError::InvalidValidator);
        }
    }
    Ok(())
}

fn map_error(error: ureq::Error) -> TransportStatus {
    match error {
        ureq::Error::Timeout(_) => TransportStatus::Timeout,
        ureq::Error::Io(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) =>
        {
            TransportStatus::Timeout
        }
        ureq::Error::HostNotFound
        | ureq::Error::ConnectionFailed
        | ureq::Error::ConnectProxyFailed(_) => TransportStatus::ConnectionFailed,
        ureq::Error::Io(_)
        | ureq::Error::Protocol(_)
        | ureq::Error::LargeResponseHeader(_, _)
        | ureq::Error::Tls(_)
        | ureq::Error::TlsRequired
        | ureq::Error::StatusCode(_)
        | ureq::Error::TooManyRedirects => TransportStatus::ConnectionFailed,
        _ => TransportStatus::ConnectionFailed,
    }
}

/// Transport failures that must be handled before updating crawler state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TransportError {
    InvalidUrl,
    InvalidValidator,
    MissingLocation { status: u16 },
    RedirectLimitExceeded { max: usize },
    RedirectRejected(RedirectRejection),
    BodyTooLarge { max: usize },
}

impl fmt::Display for TransportError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUrl => formatter.write_str("crawler transport URL is invalid"),
            Self::InvalidValidator => formatter.write_str("crawler validator header is invalid"),
            Self::MissingLocation { status } => {
                write!(
                    formatter,
                    "redirect response {status} has no valid location"
                )
            }
            Self::RedirectLimitExceeded { max } => {
                write!(formatter, "crawler redirect chain exceeds {max} hops")
            }
            Self::RedirectRejected(reason) => {
                write!(formatter, "crawler redirect rejected: {reason:?}")
            }
            Self::BodyTooLarge { max } => {
                write!(formatter, "crawler response body exceeds {max} bytes")
            }
        }
    }
}

impl std::error::Error for TransportError {}

#[cfg(test)]
mod tests {
    use super::*;
    use siftivra_crawler::{CrawlerSourceKind, DEFAULT_RESPONSE_BODY_LIMIT};

    fn endpoint() -> CrawlerEndpoint {
        CrawlerEndpoint::new(
            "fixture",
            "rss",
            "https://fixture.example/feed",
            CrawlerSourceKind::Rss,
        )
        .expect("fixture endpoint is valid")
    }

    #[test]
    fn default_transport_is_bounded_and_has_no_io_side_effect() {
        let transport = CrawlerTransport::new();
        assert_eq!(DEFAULT_RESPONSE_BODY_LIMIT, 25 * 1024 * 1024);
        assert_eq!(format!("{transport:?}"), "CrawlerTransport { .. }");
    }

    #[test]
    fn cancellation_and_fencing_are_checked_before_network_io() {
        let transport = CrawlerTransport::new();
        let first = 1;
        transport.cancel(first);
        let response = transport
            .fetch(Some(first), &endpoint(), &ResponseValidators::default())
            .expect("cancelled request returns a transport response");
        assert_eq!(response.transport, TransportStatus::Cancelled);

        let second = 2;
        transport.fence(second);
        let response = transport
            .fetch(Some(second), &endpoint(), &ResponseValidators::default())
            .expect("fenced request returns a transport response");
        assert_eq!(response.transport, TransportStatus::Cancelled);
    }

    #[test]
    fn invalid_validator_is_rejected_without_network_io() {
        let transport = CrawlerTransport::new();
        let validators = ResponseValidators {
            etag: Some("bad\nheader".to_owned()),
            last_modified: None,
        };
        assert_eq!(
            transport.fetch(None, &endpoint(), &validators),
            Err(TransportError::InvalidValidator)
        );
    }

    #[test]
    fn relative_locations_are_resolved_before_endpoint_policy_check() {
        let target = resolve_location("https://fixture.example/old/feed", "/new/feed")
            .expect("relative location resolves");
        assert_eq!(target.as_str(), "https://fixture.example/new/feed");
        endpoint()
            .validate_redirect_url(target.as_str())
            .expect("same-host redirect is allowed");
    }

    #[test]
    fn cross_host_location_is_rejected_before_follow_up_request() {
        let target = resolve_location("https://fixture.example/feed", "https://other.example/feed")
            .expect("absolute location parses");
        assert_eq!(
            endpoint().validate_redirect_url(target.as_str()),
            Err(RedirectRejection::HostNotAllowed)
        );
    }
}
