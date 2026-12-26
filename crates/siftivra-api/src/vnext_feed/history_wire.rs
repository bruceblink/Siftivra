//! History requests and projected results for the shared read worker.

use std::time::Duration;

use siftivra_contract::{
    ArticleEventRequest, ArticleSearchItem, ArticleSearchMode, ArticleSearchRequest,
    HistoryValidationError, history_since_wire_value,
};
use siftivra_core::archive::{Identity, Page, Row};
use siftivra_core::vnext::{ArticleIdentity, CanonicalArticleUrl};

use super::worker::ReadError;
use crate::history_request::HistoryRequestError;
use crate::{
    DecodeError, HttpRequest, HttpResponse, NetworkErrorKind, RequestId, ResponseError,
    TransportError, build_article_event_request, build_article_search_request,
    decode_article_event_page, decode_article_search_page,
};

/// A validated article paired with its local URL identity.
#[derive(Clone, Debug)]
pub struct HistoryArticle {
    pub identity: ArticleIdentity,
    pub item: ArticleSearchItem,
}

#[derive(Clone, Debug)]
pub struct HistorySearchPage {
    pub articles: Vec<HistoryArticle>,
    pub mode: ArticleSearchMode,
    pub dropped_item_count: usize,
}

#[derive(Clone, Debug)]
pub struct HistoryEventPage {
    pub page: Page,
    pub articles: Vec<HistoryArticle>,
    pub dropped_item_count: usize,
}

#[derive(Clone, Debug)]
pub enum HistoryRead {
    Search(HistorySearchPage),
    Event(HistoryEventPage),
}

/// Admission errors leave the previous read and view intact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryAdmissionError {
    Request(HistoryRequestError),
    Read(ReadError),
}

/// The history worker reports bounded errors without exposing response data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryFailure {
    Http(u16),
    Unavailable,
    InvalidResponse,
    Transport,
    Timeout,
    RetryAfter(Duration),
    EventIdentityChanged,
}

pub(super) enum HistoryInput {
    Search(ArticleSearchRequest),
    Event(ArticleEventRequest),
}

/// A validated, bounded request and the matching response validation input.
pub(super) struct PreparedHistory {
    request: HttpRequest,
    input: HistoryInput,
}

impl PreparedHistory {
    pub(super) fn new(endpoint: &str, input: HistoryInput) -> Result<Self, HistoryRequestError> {
        let id = RequestId::new(1);
        match input {
            HistoryInput::Search(mut search) => {
                let request = build_article_search_request(id, endpoint, &search)?;
                search.query = search.query.trim().to_owned();
                search.source_id = search.source_id.map(|source| source.trim().to_owned());
                search.since = search.since.as_ref().and_then(history_since_wire_value);
                Ok(Self {
                    request,
                    input: HistoryInput::Search(search),
                })
            }
            HistoryInput::Event(event) => {
                let request = build_article_event_request(id, endpoint, &event)?;
                Ok(Self {
                    request,
                    input: HistoryInput::Event(event),
                })
            }
        }
    }

    pub(super) fn execute<T: crate::RedirectFreeTransport>(
        mut self,
        transport: &mut T,
        id: RequestId,
    ) -> Result<HistoryRead, HistoryFailure> {
        self.request.request_id = id;
        let response = transport
            .send_without_redirects(self.request)
            .map_err(transport_failure)?;
        if response.request_id != id {
            return Err(HistoryFailure::InvalidResponse);
        }
        match self.input {
            HistoryInput::Search(search) => {
                search_page(&response, &search).map(HistoryRead::Search)
            }
            HistoryInput::Event(event) => event_page(&response, &event).map(HistoryRead::Event),
        }
    }
}

fn transport_failure(error: TransportError) -> HistoryFailure {
    match error {
        TransportError::Response(ResponseError::DeadlineElapsed { .. })
        | TransportError::Response(ResponseError::Network {
            kind: NetworkErrorKind::Timeout,
            ..
        }) => HistoryFailure::Timeout,
        _ => HistoryFailure::Transport,
    }
}

fn decode_failure(error: DecodeError) -> HistoryFailure {
    match error {
        DecodeError::UnexpectedStatus { status, .. } => HistoryFailure::Http(status),
        DecodeError::HistoryContractViolation {
            error: HistoryValidationError::SearchUnavailable,
            ..
        } => HistoryFailure::Unavailable,
        DecodeError::HistoryContractViolation {
            error: HistoryValidationError::IdentityChanged,
            ..
        } => HistoryFailure::EventIdentityChanged,
        _ => HistoryFailure::InvalidResponse,
    }
}

fn article(item: ArticleSearchItem) -> Option<HistoryArticle> {
    let identity = CanonicalArticleUrl::parse(&item.canonical_url)
        .ok()?
        .identity();
    Some(HistoryArticle { identity, item })
}

fn search_page(
    response: &HttpResponse,
    request: &ArticleSearchRequest,
) -> Result<HistorySearchPage, HistoryFailure> {
    let page = decode_article_search_page(response, request).map_err(decode_failure)?;
    let count = page.response.data.items.len();
    let articles: Vec<_> = page
        .response
        .data
        .items
        .into_iter()
        .filter_map(article)
        .collect();
    Ok(HistorySearchPage {
        dropped_item_count: page.dropped_item_count + count - articles.len(),
        articles,
        mode: page.response.data.search_mode,
    })
}

fn event_page(
    response: &HttpResponse,
    request: &ArticleEventRequest,
) -> Result<HistoryEventPage, HistoryFailure> {
    let page = decode_article_event_page(response, request).map_err(decode_failure)?;
    let mut items = page.items.into_iter();
    let mut articles = Vec::new();
    let mut rows = Vec::with_capacity(page.rows.len());
    let mut dropped = page.dropped_item_count;
    for row in page.rows {
        let visible = if row.visible {
            match items.next().and_then(article) {
                Some(article) => {
                    articles.push(article);
                    true
                }
                None => {
                    dropped += 1;
                    false
                }
            }
        } else {
            false
        };
        rows.push(Row {
            key: row.article_key,
            visible,
        });
    }
    Ok(HistoryEventPage {
        page: Page {
            requested_event_id: page.event_id,
            identity: Identity {
                canonical_id: page.identity.canonical_event_id,
                registered_at_ms: page.identity.registered_at,
            },
            limit: page.limit,
            raw_count: page.raw_item_count,
            rows,
            next: page.next_cursor,
        },
        articles,
        dropped_item_count: dropped,
    })
}
