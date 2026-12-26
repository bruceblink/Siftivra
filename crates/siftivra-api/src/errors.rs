//! Stable transport errors, request validation, and the HTTP transport port.

use std::error::Error;
use std::fmt;
use std::time::{Duration, Instant};

use super::protocol::{HttpMethod, HttpRequest, HttpResponse, RequestId};

/// Errors found before a transport can look up a route.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RequestError {
    InvalidRequestId { request_id: RequestId },
    InvalidUrl { url: String },
    InvalidResponseBodyLimit { limit: usize },
    OutsideServiceScope { request_id: RequestId },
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
            Self::OutsideServiceScope { request_id } => {
                write!(
                    formatter,
                    "request {request_id} is outside the configured service scope"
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
    /// The operation budget expired before this request was dispatched.
    DeadlineElapsed {
        request_id: RequestId,
    },
    /// A service requested that this read wait before dispatch.
    RetryAfter {
        request_id: RequestId,
        remaining: Duration,
    },
    BodyTooLarge {
        request_id: RequestId,
        limit: usize,
        actual: usize,
    },
    Network {
        request_id: RequestId,
        kind: NetworkErrorKind,
    },
}

/// A coarse native network failure class that does not expose request data.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum NetworkErrorKind {
    Timeout,
    Connection,
    Protocol,
    Tls,
    Other,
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
            Self::DeadlineElapsed { request_id } => {
                write!(
                    formatter,
                    "request {request_id} deadline elapsed before dispatch"
                )
            }
            Self::RetryAfter {
                request_id,
                remaining,
            } => {
                let seconds = remaining
                    .as_secs()
                    .saturating_add(u64::from(remaining.subsec_nanos() > 0));
                write!(
                    formatter,
                    "request {request_id} must retry after {seconds} s"
                )
            }
            Self::BodyTooLarge {
                request_id,
                limit,
                actual,
            } => write!(
                formatter,
                "request {request_id} response is {actual} bytes, over the {limit}-byte limit"
            ),
            Self::Network { request_id, kind } => {
                write!(
                    formatter,
                    "request {request_id} failed with a {kind:?} network error"
                )
            }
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

/// A transport that explicitly supports requests without HTTP redirects.
/// Implementations must return a redirect response without following it.
pub trait RedirectFreeTransport: HttpTransport {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError>;

    /// Reject an expired operation before dispatch. Blocking implementations
    /// must also enforce the remaining budget during I/O when supported.
    fn send_without_redirects_until(
        &mut self,
        request: HttpRequest,
        deadline: Instant,
    ) -> Result<HttpResponse, TransportError> {
        if Instant::now() >= deadline {
            return Err(ResponseError::DeadlineElapsed {
                request_id: request.request_id,
            }
            .into());
        }
        self.send_without_redirects(request)
    }
}

pub(crate) fn validate_request(request: &HttpRequest) -> Result<(), RequestError> {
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

pub(crate) fn normalize_base_url(base_url: String) -> Result<String, RequestError> {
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
