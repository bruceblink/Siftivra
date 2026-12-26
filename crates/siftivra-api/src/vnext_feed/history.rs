//! Nonblocking search and registered-event paging on an exclusively owned read lane.
//!
//! The host owns and reaps the `ReadOwner`. A session accepts only results from
//! its current connection and request. Event pages are dynamic, not a snapshot.

use std::fmt;

use siftivra_contract::{ArticleSearchRequest, normalize_history_since};
use siftivra_core::archive::Identity as EventIdentity;

use super::FeedConnection;
use super::history_wire::HistoryInput;
pub use super::history_wire::{
    HistoryAdmissionError, HistoryArticle, HistoryEventPage, HistoryFailure, HistoryRead,
    HistorySearchPage,
};
use super::worker::{ReadClient, ReadError, ReadOutcome};
use crate::RequestId;
pub use crate::history_request::HistoryRequestError;

mod event;

use event::{EventAttempt, EventView};
pub use event::{MAX_EMPTY_EVENT_PAGES, MAX_EVENT_PAGES};

/// The last settled search state, or the current explicit request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistorySearchStatus {
    Idle,
    Loading,
    Ready,
    Stale(HistoryFailure),
    Failed(HistoryFailure),
    Closed,
}

/// The last settled event state, or the current explicit page request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryEventStatus {
    Idle,
    Loading,
    Ready,
    Failed(HistoryFailure),
    ReloadRequired,
    /// Five empty pages were accepted. An explicit action can continue.
    Continue,
    Capacity,
    Closed,
}

/// An admission error leaves the previously accepted view and request intact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistorySessionError {
    ConnectionRequired,
    Closed,
    Admission(HistoryAdmissionError),
    EventNotRegistered,
    NoEvent,
    EventBusy,
    EventComplete,
    EventCapacity,
    ReloadRequired,
}

impl fmt::Display for HistorySessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "History request failed: {self:?}")
    }
}

impl std::error::Error for HistorySessionError {}

/// Search identity uses the same normalized values as the request and echo.
#[derive(PartialEq)]
struct SearchKey {
    query: String,
    source: Option<String>,
    since_ms: Option<u64>,
    limit: usize,
}

impl SearchKey {
    fn from_validated(request: &ArticleSearchRequest) -> Self {
        Self {
            query: request.query.trim().to_owned(),
            source: request
                .source_id
                .as_deref()
                .map(str::trim)
                .map(str::to_owned),
            since_ms: request
                .since
                .as_ref()
                .and_then(normalize_history_since)
                .and_then(|value| value.as_u64()),
            limit: request.limit,
        }
    }
}

struct SearchSnapshot {
    key: SearchKey,
    page: HistorySearchPage,
}

enum Pending {
    Search(RequestId, SearchKey),
    Event(RequestId, Box<EventAttempt>),
}

impl Pending {
    fn id(&self) -> RequestId {
        match self {
            Self::Search(id, _) | Self::Event(id, _) => *id,
        }
    }
}

/// A host supplies one exclusive read client and a validated connection.
/// Search starts explicitly. An event action can advance through bounded empty pages.
pub struct HistorySession {
    client: ReadClient,
    connection: Option<FeedConnection>,
    search: Option<SearchSnapshot>,
    search_status: HistorySearchStatus,
    event: Option<EventView>,
    event_status: HistoryEventStatus,
    pending: Option<Pending>,
    closed: bool,
}

impl HistorySession {
    pub fn new(client: ReadClient) -> Self {
        Self {
            client,
            connection: None,
            search: None,
            search_status: HistorySearchStatus::Idle,
            event: None,
            event_status: HistoryEventStatus::Idle,
            pending: None,
            closed: false,
        }
    }

    /// Replacing a scope invalidates all its results and pending requests.
    /// A refreshed connection with the same scope keeps the current view.
    pub fn set_connection(&mut self, connection: Option<FeedConnection>) {
        if self.closed {
            return;
        }
        let same_scope = match (&self.connection, &connection) {
            (Some(previous), Some(next)) => previous.same_scope(next),
            (None, None) => true,
            _ => false,
        };
        if !same_scope {
            self.cancel();
            self.search = None;
            self.search_status = HistorySearchStatus::Idle;
            self.clear_event();
        }
        self.connection = connection;
    }

    /// Starts a new search after the request has passed admission checks.
    pub fn search(
        &mut self,
        request: ArticleSearchRequest,
    ) -> Result<RequestId, HistorySessionError> {
        let connection = self.connected()?;
        let id = self
            .client
            .history(connection, HistoryInput::Search(request.clone()))
            .map_err(HistorySessionError::Admission)?;
        let key = SearchKey::from_validated(&request);
        self.discard_pending();
        self.pending = Some(Pending::Search(id, key));
        Ok(id)
    }

    pub fn search_status(&self) -> HistorySearchStatus {
        if self.closed {
            HistorySearchStatus::Closed
        } else if matches!(self.pending, Some(Pending::Search(..))) {
            HistorySearchStatus::Loading
        } else {
            self.search_status
        }
    }

    /// A stale page belongs to the same normalized query as the failed search.
    pub fn search_page(&self) -> Option<&HistorySearchPage> {
        if self.search_is_changing() {
            return None;
        }
        self.search.as_ref().map(|snapshot| &snapshot.page)
    }

    /// The old page remains available for cancellation, but cannot appear under
    /// a different pending query.
    fn search_is_changing(&self) -> bool {
        match &self.pending {
            Some(Pending::Search(_, key)) => self.search.as_ref().is_none_or(|old| old.key != *key),
            _ => false,
        }
    }

    pub fn poll(&mut self) -> bool {
        let Some(result) = self.client.poll() else {
            return false;
        };
        if self.pending.as_ref().map(Pending::id) != Some(result.request_id) {
            return false;
        }
        let pending = self.pending.take().expect("matching history request");
        let outcome = match result.outcome {
            ReadOutcome::History(result) => result,
            _ => Err(HistoryFailure::Transport),
        };
        match pending {
            Pending::Search(_, key) => self.apply_search(key, outcome),
            Pending::Event(_, attempt) => self.apply_event(*attempt, outcome),
        }
        true
    }

    fn apply_search(&mut self, key: SearchKey, result: Result<HistoryRead, HistoryFailure>) {
        let same_query = self.search.as_ref().is_some_and(|old| old.key == key);
        match result {
            Ok(HistoryRead::Search(page)) => {
                // A partial response cannot silently replace a complete page.
                let keep_complete = same_query
                    && page.dropped_item_count > 0
                    && self
                        .search
                        .as_ref()
                        .is_some_and(|old| old.page.dropped_item_count == 0);
                if keep_complete {
                    self.search_status =
                        HistorySearchStatus::Stale(HistoryFailure::InvalidResponse);
                } else {
                    self.search = Some(SearchSnapshot { key, page });
                    self.search_status = HistorySearchStatus::Ready;
                    let keep_event = same_query
                        && self.event.as_ref().is_some_and(|event| {
                            self.search.as_ref().is_some_and(|snapshot| {
                                snapshot.page.articles.iter().any(|article| {
                                    article.item.event_id.as_deref() == Some(event.id())
                                })
                            })
                        });
                    if !keep_event {
                        self.clear_event();
                    }
                }
            }
            other => {
                let failure = other.err().unwrap_or(HistoryFailure::InvalidResponse);
                if same_query {
                    self.search_status = HistorySearchStatus::Stale(failure);
                } else {
                    self.search = None;
                    self.search_status = HistorySearchStatus::Failed(failure);
                    self.clear_event();
                }
            }
        }
    }

    fn connected(&self) -> Result<&FeedConnection, HistorySessionError> {
        if self.closed {
            return Err(HistorySessionError::Closed);
        }
        self.connection
            .as_ref()
            .ok_or(HistorySessionError::ConnectionRequired)
    }

    /// Cancels the current request and restores the last settled view.
    pub fn cancel(&mut self) {
        if self.pending.is_some() {
            self.client.cancel();
            self.discard_pending();
        }
    }

    fn discard_pending(&mut self) {
        if let Some(Pending::Event(_, attempt)) = self.pending.take()
            && !attempt.is_replacement()
            && let Some(event) = self.event.as_mut()
        {
            event.cancel(&attempt);
        }
    }

    /// Stops this lane. The host must still reap its owner off the UI thread.
    pub fn close(&mut self) {
        self.client.close();
        self.discard_pending();
        self.closed = true;
    }

    fn clear_event(&mut self) {
        self.event = None;
        self.event_status = HistoryEventStatus::Idle;
    }
}
