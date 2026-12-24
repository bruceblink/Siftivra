//! Read-only orchestration for the validated S2 history endpoints.
//!
//! `HistoryClient` only builds GET requests, delegates them to the injected
//! transport, and sends the response through the existing decode boundary. It
//! does not retry, schedule, or perform write operations.

use std::error::Error;
use std::fmt;

use siftivra_contract::{
    ArticleEventPage, ArticleEventRequest, ArticleEventResponse, ArticleSearchPage,
    ArticleSearchRequest, ArticleSearchResponse,
};

use crate::errors::{HttpTransport, TransportError};
use crate::history_request::{
    HistoryRequestError, build_article_event_request, build_article_search_request,
    normalize_base_url,
};
use crate::protocol::{
    DecodeError, RequestId, decode_article_event, decode_article_event_page, decode_article_search,
    decode_article_search_page,
};

/// Errors returned by the history orchestration boundary.
///
/// Display text deliberately avoids URLs, request bodies, response bodies, and
/// caller supplied query values. Callers that need structured diagnostics can
/// match the variants without exposing their contents to logs.
#[derive(Debug)]
pub enum HistoryClientError {
    Request(HistoryRequestError),
    Transport(TransportError),
    Decode(DecodeError),
}

impl fmt::Display for HistoryClientError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Request(error) => write!(formatter, "history request rejected: {error}"),
            Self::Transport(_) => formatter.write_str("history transport request failed"),
            Self::Decode(DecodeError::UnexpectedStatus { status, .. }) => {
                write!(formatter, "history service returned HTTP {status}")
            }
            Self::Decode(_) => formatter.write_str("history response validation failed"),
        }
    }
}

impl Error for HistoryClientError {}

/// A single-node, read-only history client with an injected HTTP transport.
pub struct HistoryClient<T> {
    base_url: String,
    transport: T,
}

impl<T> HistoryClient<T>
where
    T: HttpTransport,
{
    pub fn new(base_url: &str, transport: T) -> Result<Self, HistoryClientError> {
        Ok(Self {
            base_url: normalize_base_url(base_url).map_err(HistoryClientError::Request)?,
            transport,
        })
    }

    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    pub fn search(
        &mut self,
        request_id: RequestId,
        request: &ArticleSearchRequest,
    ) -> Result<ArticleSearchResponse, HistoryClientError> {
        let http_request = build_article_search_request(request_id, &self.base_url, request)
            .map_err(HistoryClientError::Request)?;
        let response = self
            .transport
            .send(http_request)
            .map_err(HistoryClientError::Transport)?;
        decode_article_search(response, request).map_err(HistoryClientError::Decode)
    }

    /// Reads a search page and independently projects rows that fail the
    /// article contract while retaining the validated response envelope.
    pub fn search_page(
        &mut self,
        request_id: RequestId,
        request: &ArticleSearchRequest,
    ) -> Result<ArticleSearchPage, HistoryClientError> {
        let http_request = build_article_search_request(request_id, &self.base_url, request)
            .map_err(HistoryClientError::Request)?;
        let response = self
            .transport
            .send(http_request)
            .map_err(HistoryClientError::Transport)?;
        decode_article_search_page(response, request).map_err(HistoryClientError::Decode)
    }

    pub fn event(
        &mut self,
        request_id: RequestId,
        request: &ArticleEventRequest,
    ) -> Result<ArticleEventResponse, HistoryClientError> {
        let http_request = build_article_event_request(request_id, &self.base_url, request)
            .map_err(HistoryClientError::Request)?;
        let response = self
            .transport
            .send(http_request)
            .map_err(HistoryClientError::Transport)?;
        decode_article_event(response, request).map_err(HistoryClientError::Decode)
    }

    /// Reads one event page while projecting malformed rows independently.
    pub fn event_page(
        &mut self,
        request_id: RequestId,
        request: &ArticleEventRequest,
    ) -> Result<ArticleEventPage, HistoryClientError> {
        let http_request = build_article_event_request(request_id, &self.base_url, request)
            .map_err(HistoryClientError::Request)?;
        let response = self
            .transport
            .send(http_request)
            .map_err(HistoryClientError::Transport)?;
        decode_article_event_page(response, request).map_err(HistoryClientError::Decode)
    }
}
