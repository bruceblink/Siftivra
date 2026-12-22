//! Policy-only HTTP adapter for bounded crawler responses.
//!
//! This module deliberately does not open sockets. A transport supplies an
//! already bounded [`CrawlerHttpResponse`], and this adapter validates its
//! endpoint, redirect chain, status, and body before selecting the parser.
//! State changes happen only after a 2xx response parses successfully. A 304
//! keeps the previous batch and cursor; all other failures keep the previous
//! success and cursor unchanged.

use std::time::Duration;

use crate::{
    CrawlBatch, CrawlError, CrawlLimits, FeedFormat, GitHubFeedKind, HACKERNEWS_PARSER_VERSION,
    PARSER_VERSION, parse_feed, parse_github, parse_hackernews,
};

#[path = "http_adapter_policy.rs"]
mod policy;
pub use policy::EndpointError;
use policy::{ParsedUrl, is_private_host, normalize_host, parse_url, validate_identifier};

/// Default request deadline required by the crawler network policy.
pub const DEFAULT_REQUEST_DEADLINE: Duration = Duration::from_secs(15);
/// Hard upper bound for a response body before parser limits are applied.
pub const DEFAULT_RESPONSE_BODY_LIMIT: usize = 25 * 1024 * 1024;
/// Default minimum interval between requests for one endpoint.
pub const DEFAULT_MIN_INTERVAL: Duration = Duration::from_secs(120);
/// Maximum cursor size retained by the policy-only state.
pub const MAX_CURSOR_BYTES: usize = 4 * 1024;

/// Source syntax and endpoint identity used to select a parser.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrawlerSourceKind {
    Rss,
    Atom,
    HackerNews,
    GitHubReleaseApi,
    GitHubCommitApi,
    GitHubReleaseAtom,
    GitHubCommitAtom,
}

impl CrawlerSourceKind {
    /// Returns the parser version that is persisted with a successful batch.
    pub const fn parser_version(self) -> &'static str {
        match self {
            Self::Rss | Self::Atom => PARSER_VERSION,
            Self::HackerNews => HACKERNEWS_PARSER_VERSION,
            Self::GitHubReleaseApi => crate::GITHUB_RELEASE_API_PARSER_VERSION,
            Self::GitHubCommitApi => crate::GITHUB_COMMIT_API_PARSER_VERSION,
            Self::GitHubReleaseAtom => crate::GITHUB_RELEASE_ATOM_PARSER_VERSION,
            Self::GitHubCommitAtom => crate::GITHUB_COMMIT_ATOM_PARSER_VERSION,
        }
    }

    fn parse(
        self,
        source_id: &str,
        body: &[u8],
        limits: CrawlLimits,
    ) -> Result<CrawlBatch, CrawlError> {
        match self {
            Self::Rss => ensure_feed_format(parse_feed(source_id, body, limits)?, FeedFormat::Rss2),
            Self::Atom => {
                ensure_feed_format(parse_feed(source_id, body, limits)?, FeedFormat::Atom)
            }
            Self::HackerNews => parse_hackernews(source_id, body, limits),
            Self::GitHubReleaseApi => {
                parse_github(source_id, body, limits, GitHubFeedKind::ReleaseApi)
            }
            Self::GitHubCommitApi => {
                parse_github(source_id, body, limits, GitHubFeedKind::CommitApi)
            }
            Self::GitHubReleaseAtom => {
                parse_github(source_id, body, limits, GitHubFeedKind::ReleaseAtom)
            }
            Self::GitHubCommitAtom => {
                parse_github(source_id, body, limits, GitHubFeedKind::CommitAtom)
            }
        }
    }
}

fn ensure_feed_format(batch: CrawlBatch, expected: FeedFormat) -> Result<CrawlBatch, CrawlError> {
    if batch.format == expected {
        Ok(batch)
    } else {
        Err(CrawlError::UnsupportedFormat)
    }
}

/// Redirect handling mode. `SameHost` is the default and is the safest mode
/// for a source endpoint. `AllowedHosts` is explicit opt-in for a reviewed
/// endpoint that has more than one known public host.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RedirectPolicy {
    SameHost,
    AllowedHosts,
}

/// Request limits and scheduling metadata. This is metadata for a scheduler;
/// the policy-only adapter does not sleep or perform network I/O.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CrawlerRequestPolicy {
    pub deadline: Duration,
    pub max_response_bytes: usize,
    pub max_items: usize,
    pub min_interval: Duration,
}

impl Default for CrawlerRequestPolicy {
    fn default() -> Self {
        Self {
            deadline: DEFAULT_REQUEST_DEADLINE,
            max_response_bytes: DEFAULT_RESPONSE_BODY_LIMIT,
            max_items: 100,
            min_interval: DEFAULT_MIN_INTERVAL,
        }
    }
}

impl CrawlerRequestPolicy {
    fn validate(self) -> Result<(), EndpointError> {
        if self.deadline.is_zero() {
            return Err(EndpointError::ZeroDeadline);
        }
        if self.max_response_bytes == 0 {
            return Err(EndpointError::ZeroResponseLimit);
        }
        if self.max_response_bytes > DEFAULT_RESPONSE_BODY_LIMIT {
            return Err(EndpointError::ResponseLimitExceeded {
                max: self.max_response_bytes,
                hard_max: DEFAULT_RESPONSE_BODY_LIMIT,
            });
        }
        if self.max_items == 0 {
            return Err(EndpointError::ZeroItemLimit);
        }
        Ok(())
    }
}

/// A validated endpoint configuration. Construction rejects non-HTTPS,
/// private, userinfo, and unknown-host URLs before a transport can use it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrawlerEndpoint {
    pub source_id: String,
    pub endpoint_id: String,
    pub url: String,
    pub kind: CrawlerSourceKind,
    pub allowed_hosts: Vec<String>,
    pub redirect_policy: RedirectPolicy,
    pub request_policy: CrawlerRequestPolicy,
    pub parser_limits: CrawlLimits,
}

impl CrawlerEndpoint {
    /// Creates an HTTPS endpoint whose initial host is the only allowed host.
    pub fn new(
        source_id: impl Into<String>,
        endpoint_id: impl Into<String>,
        url: impl Into<String>,
        kind: CrawlerSourceKind,
    ) -> Result<Self, EndpointError> {
        let source_id = source_id.into();
        let endpoint_id = endpoint_id.into();
        validate_identifier(&source_id, "source_id")?;
        validate_identifier(&endpoint_id, "endpoint_id")?;
        let url = url.into();
        let parsed = parse_url(&url).ok_or(EndpointError::InvalidUrl)?;
        if parsed.scheme != "https" {
            return Err(EndpointError::InsecureTransport);
        }
        if is_private_host(&parsed.host) {
            return Err(EndpointError::PrivateHost);
        }
        let request_policy = CrawlerRequestPolicy::default();
        request_policy.validate()?;
        Ok(Self {
            source_id,
            endpoint_id,
            url,
            kind,
            allowed_hosts: vec![parsed.host],
            redirect_policy: RedirectPolicy::SameHost,
            request_policy,
            parser_limits: CrawlLimits::default(),
        })
    }

    /// Replaces the public host allowlist. The endpoint's own host must stay
    /// in the list so endpoint identity cannot be changed accidentally.
    pub fn with_allowed_hosts(
        mut self,
        hosts: impl IntoIterator<Item = impl Into<String>>,
    ) -> Result<Self, EndpointError> {
        let endpoint_host = parse_url(&self.url).ok_or(EndpointError::InvalidUrl)?.host;
        let mut normalized = Vec::new();
        for host in hosts {
            let host = normalize_host(&host.into()).ok_or(EndpointError::InvalidHost)?;
            if is_private_host(&host) {
                return Err(EndpointError::PrivateHost);
            }
            if !normalized.contains(&host) {
                normalized.push(host);
            }
        }
        if normalized.is_empty() {
            return Err(EndpointError::EmptyAllowedHosts);
        }
        if !normalized.contains(&endpoint_host) {
            return Err(EndpointError::EndpointHostNotAllowed);
        }
        self.allowed_hosts = normalized;
        Ok(self)
    }

    pub fn with_redirect_policy(mut self, policy: RedirectPolicy) -> Self {
        self.redirect_policy = policy;
        self
    }

    pub fn with_request_policy(
        mut self,
        policy: CrawlerRequestPolicy,
    ) -> Result<Self, EndpointError> {
        policy.validate()?;
        self.request_policy = policy;
        Ok(self)
    }

    pub fn with_parser_limits(mut self, limits: CrawlLimits) -> Result<Self, EndpointError> {
        if limits.max_bytes == 0 || limits.max_items == 0 {
            return Err(EndpointError::ZeroParserLimit);
        }
        self.parser_limits = limits;
        Ok(self)
    }

    /// Validates a response URL before a transport follows or accepts it.
    ///
    /// This is public so a native transport can reject an unsafe redirect
    /// before opening the next connection. The same policy is applied again
    /// by [`apply_response`] after the transport returns its redirect chain.
    pub fn validate_redirect_url(&self, candidate: &str) -> Result<(), RedirectRejection> {
        let endpoint_host = parse_url(&self.url)
            .ok_or(RedirectRejection::InvalidUrl)?
            .host;
        let parsed = parse_url(candidate).ok_or(RedirectRejection::InvalidUrl)?;
        validate_redirect_host(self, &endpoint_host, &parsed)
    }
}

/// A response validator returned by a source. Values are retained only after
/// a successful parse or a 304 response.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ResponseValidators {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
}

/// Response headers needed by conditional requests and rate limiting.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CrawlerResponseHeaders {
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub retry_after: Option<String>,
}

impl CrawlerResponseHeaders {
    fn validators(&self) -> ResponseValidators {
        ResponseValidators {
            etag: self.etag.clone(),
            last_modified: self.last_modified.clone(),
        }
    }

    fn retry_after_value(&self) -> Option<RetryAfter> {
        self.retry_after.as_deref().map(RetryAfter::parse)
    }
}

/// A Retry-After value. HTTP dates are retained as opaque bounded metadata;
/// scheduling code can convert them with its own clock implementation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RetryAfter {
    Seconds(u64),
    HttpDate(String),
    Invalid,
}

impl RetryAfter {
    fn parse(value: &str) -> Self {
        let value = value.trim();
        if let Ok(seconds) = value.parse::<u64>() {
            return Self::Seconds(seconds);
        }
        if value.is_empty()
            || value.encode_utf16().count() > 128
            || value.chars().any(|character| character.is_control())
        {
            Self::Invalid
        } else {
            Self::HttpDate(value.to_owned())
        }
    }
}

/// Redirect hop supplied by a transport after it followed a redirect.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedirectHop {
    pub status: u16,
    pub location: String,
}

impl RedirectHop {
    pub fn new(status: u16, location: impl Into<String>) -> Self {
        Self {
            status,
            location: location.into(),
        }
    }
}

/// Transport result metadata. The adapter consumes only completed responses;
/// failures are classified without attempting a retry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportStatus {
    Complete,
    Timeout,
    Cancelled,
    ConnectionFailed,
}

/// A bounded response fixture or transport result. `body` must already be
/// bounded by the transport; the adapter checks the configured cap again.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrawlerHttpResponse {
    pub transport: TransportStatus,
    pub status: Option<u16>,
    pub final_url: Option<String>,
    pub redirects: Vec<RedirectHop>,
    pub headers: CrawlerResponseHeaders,
    pub body: Vec<u8>,
}

impl CrawlerHttpResponse {
    pub fn status(status: u16, final_url: impl Into<String>, body: impl Into<Vec<u8>>) -> Self {
        Self {
            transport: TransportStatus::Complete,
            status: Some(status),
            final_url: Some(final_url.into()),
            redirects: Vec::new(),
            headers: CrawlerResponseHeaders::default(),
            body: body.into(),
        }
    }

    pub fn ok(final_url: impl Into<String>, body: impl Into<Vec<u8>>) -> Self {
        Self::status(200, final_url, body)
    }

    pub fn transport_failure(transport: TransportStatus) -> Self {
        Self {
            transport,
            status: None,
            final_url: None,
            redirects: Vec::new(),
            headers: CrawlerResponseHeaders::default(),
            body: Vec::new(),
        }
    }
}

/// Last accepted batch and source health fields. Failure outcomes leave
/// `last_success_at_millis`, `cursor`, `last_batch`, and validators unchanged.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CrawlerState {
    pub last_attempt_at_millis: Option<u64>,
    pub last_success_at_millis: Option<u64>,
    pub cursor: Option<String>,
    pub validators: ResponseValidators,
    pub last_batch: Option<CrawlBatch>,
}

/// A policy result that does not depend on UI or storage state.
#[derive(Clone, Debug, PartialEq)]
pub enum CrawlerOutcome {
    Parsed { batch: CrawlBatch },
    NotModified { retained_batch: Option<CrawlBatch> },
    AuthRequired,
    Blocked,
    NotFound,
    RateLimited { retry_after: Option<RetryAfter> },
    Unreachable { reason: UnreachableReason },
    InvalidPayload { error: CrawlError },
    BodyTooLarge { actual: usize, max: usize },
    RedirectRejected { reason: RedirectRejection },
    InvalidResponse { reason: ResponseRejection },
    UnexpectedStatus { status: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnreachableReason {
    Server { status: u16 },
    Timeout,
    Cancelled,
    ConnectionFailed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RedirectRejection {
    MissingFinalUrl,
    InvalidUrl,
    InsecureTransport,
    PrivateHost,
    HostNotAllowed,
    CrossHost { expected: String, actual: String },
    InvalidRedirectStatus { status: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResponseRejection {
    MissingStatus,
    CursorTooLarge,
}

/// Applies a completed response to the source state. `next_cursor` is only
/// committed after a successful 2xx parse; `None` leaves the old cursor intact.
pub fn apply_response(
    endpoint: &CrawlerEndpoint,
    response: &CrawlerHttpResponse,
    state: &mut CrawlerState,
    observed_at_millis: u64,
    next_cursor: Option<&str>,
) -> CrawlerOutcome {
    state.last_attempt_at_millis = Some(observed_at_millis);
    match response.transport {
        TransportStatus::Complete => {}
        TransportStatus::Timeout => {
            return CrawlerOutcome::Unreachable {
                reason: UnreachableReason::Timeout,
            };
        }
        TransportStatus::Cancelled => {
            return CrawlerOutcome::Unreachable {
                reason: UnreachableReason::Cancelled,
            };
        }
        TransportStatus::ConnectionFailed => {
            return CrawlerOutcome::Unreachable {
                reason: UnreachableReason::ConnectionFailed,
            };
        }
    }
    if let Err(reason) = validate_response_urls(endpoint, response) {
        return CrawlerOutcome::RedirectRejected { reason };
    }
    if response.body.len() > endpoint.request_policy.max_response_bytes {
        return CrawlerOutcome::BodyTooLarge {
            actual: response.body.len(),
            max: endpoint.request_policy.max_response_bytes,
        };
    }
    let Some(status) = response.status else {
        return CrawlerOutcome::InvalidResponse {
            reason: ResponseRejection::MissingStatus,
        };
    };
    match status {
        200..=299 => match parse_response(endpoint, response) {
            Ok(batch) => commit_success(
                endpoint,
                response,
                state,
                observed_at_millis,
                next_cursor,
                batch,
            ),
            Err(error) => CrawlerOutcome::InvalidPayload { error },
        },
        304 => {
            state.validators = merge_validators(&state.validators, &response.headers);
            CrawlerOutcome::NotModified {
                retained_batch: state.last_batch.clone(),
            }
        }
        401 => CrawlerOutcome::AuthRequired,
        403 => CrawlerOutcome::Blocked,
        404 => CrawlerOutcome::NotFound,
        429 => CrawlerOutcome::RateLimited {
            retry_after: response.headers.retry_after_value(),
        },
        500..=599 => CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Server { status },
        },
        _ => CrawlerOutcome::UnexpectedStatus { status },
    }
}

fn commit_success(
    endpoint: &CrawlerEndpoint,
    response: &CrawlerHttpResponse,
    state: &mut CrawlerState,
    observed_at_millis: u64,
    next_cursor: Option<&str>,
    batch: CrawlBatch,
) -> CrawlerOutcome {
    if next_cursor.is_some_and(|cursor| cursor.encode_utf16().count() > MAX_CURSOR_BYTES) {
        return CrawlerOutcome::InvalidResponse {
            reason: ResponseRejection::CursorTooLarge,
        };
    }
    state.last_success_at_millis = Some(observed_at_millis);
    if let Some(cursor) = next_cursor {
        state.cursor = Some(cursor.to_owned());
    }
    state.validators = response.headers.validators();
    state.last_batch = Some(batch.clone());
    debug_assert_eq!(batch.parser_version, endpoint.kind.parser_version());
    CrawlerOutcome::Parsed { batch }
}

fn parse_response(
    endpoint: &CrawlerEndpoint,
    response: &CrawlerHttpResponse,
) -> Result<CrawlBatch, CrawlError> {
    let limits = CrawlLimits {
        max_bytes: endpoint
            .parser_limits
            .max_bytes
            .min(endpoint.request_policy.max_response_bytes),
        max_items: endpoint
            .parser_limits
            .max_items
            .min(endpoint.request_policy.max_items),
        max_text_utf16: endpoint.parser_limits.max_text_utf16,
        max_depth: endpoint.parser_limits.max_depth,
    };
    endpoint
        .kind
        .parse(&endpoint.source_id, &response.body, limits)
}

fn merge_validators(
    old: &ResponseValidators,
    headers: &CrawlerResponseHeaders,
) -> ResponseValidators {
    ResponseValidators {
        etag: headers.etag.clone().or_else(|| old.etag.clone()),
        last_modified: headers
            .last_modified
            .clone()
            .or_else(|| old.last_modified.clone()),
    }
}

fn validate_response_urls(
    endpoint: &CrawlerEndpoint,
    response: &CrawlerHttpResponse,
) -> Result<(), RedirectRejection> {
    for hop in &response.redirects {
        if !matches!(hop.status, 301 | 302 | 303 | 307 | 308) {
            return Err(RedirectRejection::InvalidRedirectStatus { status: hop.status });
        }
        endpoint.validate_redirect_url(&hop.location)?;
    }
    let final_url = response
        .final_url
        .as_deref()
        .ok_or(RedirectRejection::MissingFinalUrl)?;
    endpoint.validate_redirect_url(final_url)
}

fn validate_redirect_host(
    endpoint: &CrawlerEndpoint,
    endpoint_host: &str,
    parsed: &ParsedUrl,
) -> Result<(), RedirectRejection> {
    if parsed.scheme != "https" {
        return Err(RedirectRejection::InsecureTransport);
    }
    if is_private_host(&parsed.host) {
        return Err(RedirectRejection::PrivateHost);
    }
    if !endpoint.allowed_hosts.contains(&parsed.host) {
        return Err(RedirectRejection::HostNotAllowed);
    }
    if endpoint.redirect_policy == RedirectPolicy::SameHost && parsed.host != endpoint_host {
        return Err(RedirectRejection::CrossHost {
            expected: endpoint_host.to_owned(),
            actual: parsed.host.clone(),
        });
    }
    Ok(())
}
