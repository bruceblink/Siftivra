//! Nonblocking Feed session for a host that owns a `ReadOwner` and its client.
//!
//! The session owns presentation state. The owner remains responsible for
//! closing and joining the worker on a non-UI thread.

use std::fmt;
use std::sync::Arc;

use siftivra_core::vnext::ArticleIdentity;
use siftivra_core::vnext::feed::{
    FeedAnchor, FeedApplication, FeedCatalog, FeedColumn, FeedSourceType,
};

use super::connection::{ConnectionError, FeedConnection, FeedSource};
use super::worker::{ReadClient, ReadError, ReadOutcome};
use crate::RequestId;

/// Connection status describes the latest connection attempt. A failed
/// attempt leaves the previously validated connection available.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionStatus {
    Offline,
    Connecting,
    Connected,
    Failed(ConnectionError),
    ReaderStopped,
    Closed,
}

/// Submission errors leave the previously accepted request and view intact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedSessionError {
    ConnectionRequired,
    ConnectPending,
    Query(ConnectionError),
    Read(ReadError),
    QueryRejected,
}

impl fmt::Display for FeedSessionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Feed session request failed: {self:?}")
    }
}

impl std::error::Error for FeedSessionError {}

enum Pending {
    Connect(RequestId),
    Refresh(RequestId, Arc<FeedCatalog>),
}

impl Pending {
    fn id(&self) -> RequestId {
        match self {
            Self::Connect(id) | Self::Refresh(id, _) => *id,
        }
    }
}

/// Holds one accepted connection, the visible Feed, and the latest submitted
/// request. The session exclusively uses its client lane. Connecting never
/// implicitly requests articles; the `ReadOwner` still owns worker cleanup.
pub struct FeedSession {
    client: ReadClient,
    connection: Option<FeedConnection>,
    feed: FeedApplication,
    pending: Option<Pending>,
    status: ConnectionStatus,
}

impl FeedSession {
    pub fn new(client: ReadClient) -> Self {
        Self {
            client,
            connection: None,
            feed: FeedApplication::default(),
            pending: None,
            status: ConnectionStatus::Offline,
        }
    }

    /// Starts discovery. The old connection and view remain available until
    /// the new node and catalog have both been validated.
    pub fn connect(
        &mut self,
        endpoint: String,
        account: String,
        profile: String,
    ) -> Result<RequestId, FeedSessionError> {
        self.ensure_reader()?;
        let id = self
            .client
            .connect(endpoint, account, profile)
            .map_err(FeedSessionError::Read)?;
        self.feed.cancel();
        self.pending = Some(Pending::Connect(id));
        self.status = ConnectionStatus::Connecting;
        Ok(id)
    }

    /// Refreshes only the explicitly connected endpoint. A changed address
    /// must first be connected, even when an old Feed remains visible.
    pub fn refresh(
        &mut self,
        endpoint: &str,
        sources: impl IntoIterator<Item = String>,
        since_ms: Option<u64>,
        limit: usize,
    ) -> Result<RequestId, FeedSessionError> {
        self.ensure_reader()?;
        if matches!(self.pending, Some(Pending::Connect(_))) {
            return Err(FeedSessionError::ConnectPending);
        }
        let connection = self
            .connection
            .as_ref()
            .filter(|connection| connection.matches_endpoint(endpoint))
            .ok_or(FeedSessionError::ConnectionRequired)?;
        let query = connection
            .query(sources, since_ms, limit)
            .map_err(FeedSessionError::Query)?;
        let id = self
            .feed
            .start_with_admission(query, |ticket| {
                self.client.fetch(connection.clone(), ticket)
            })
            .map_err(FeedSessionError::Read)?
            .ok_or(FeedSessionError::QueryRejected)?;
        self.pending = Some(Pending::Refresh(id, connection.shared_catalog()));
        self.status = ConnectionStatus::Connected;
        Ok(id)
    }

    /// Applies at most one accepted result. Worker admission and polling never
    /// wait for transport I/O.
    pub fn poll(&mut self) -> bool {
        let Some(event) = self.client.poll() else {
            return false;
        };
        if self.pending.as_ref().map(Pending::id) != Some(event.request_id) {
            return false;
        }
        let pending = self.pending.take().expect("matching pending request");
        match (pending, event.outcome) {
            (Pending::Connect(_), ReadOutcome::Connected(Ok(connection))) => {
                if self
                    .connection
                    .as_ref()
                    .is_none_or(|old| !old.same_scope(&connection))
                {
                    self.feed.clear_current();
                }
                self.connection = Some(connection);
                self.status = ConnectionStatus::Connected;
            }
            (Pending::Connect(_), ReadOutcome::Connected(Err(error))) => {
                self.status = ConnectionStatus::Failed(error);
            }
            (Pending::Refresh(_, catalog), ReadOutcome::Feed { ticket, result }) => {
                self.feed.apply_with_catalog(&ticket, result, catalog);
            }
            // A stopped worker cannot deliver another result. Keep the last
            // accepted view while clearing its in-flight indication.
            _ => {
                self.feed.cancel();
                self.status = ConnectionStatus::ReaderStopped;
            }
        }
        true
    }

    /// Cancels the current request without discarding the validated connection
    /// or its last accepted Feed.
    pub fn cancel(&mut self) {
        if self.pending.take().is_some() {
            self.client.cancel();
            self.feed.cancel();
            self.status = if self.connection.is_some() {
                ConnectionStatus::Connected
            } else {
                ConnectionStatus::Offline
            };
        }
    }

    /// Stops admission and invalidates results. The host must still reap the
    /// `ReadOwner` from its cleanup coordinator.
    pub fn close(&mut self) {
        self.client.close();
        self.feed.cancel();
        self.pending = None;
        self.status = ConnectionStatus::Closed;
    }

    pub fn connection_status(&self) -> ConnectionStatus {
        self.status
    }

    pub fn sources(&self) -> impl Iterator<Item = &FeedSource> {
        self.connection.iter().flat_map(FeedConnection::sources)
    }

    pub fn feed(&self) -> &FeedApplication {
        &self.feed
    }

    pub fn select_visible(&mut self, search: &str, article: ArticleIdentity) -> bool {
        self.feed.select_visible(search, article)
    }

    /// Select only a row visible under the same local filters as the host view.
    pub fn select_visible_filtered(
        &mut self,
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
        article: ArticleIdentity,
    ) -> bool {
        self.feed
            .select_visible_filtered(search, column, source_type, article)
    }

    /// Clear a selection that became hidden after a local filter change.
    pub fn retain_visible_selection(
        &mut self,
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
    ) -> bool {
        self.feed
            .retain_visible_selection(search, column, source_type)
    }

    /// A host may only anchor a row in the currently displayed snapshot.
    pub fn set_anchor(&mut self, anchor: Option<FeedAnchor>) -> bool {
        if anchor.is_some_and(|anchor| {
            !self
                .feed
                .articles()
                .iter()
                .any(|article| article.identity == anchor.article)
        }) {
            return false;
        }
        self.feed.anchor = anchor;
        true
    }

    fn ensure_reader(&self) -> Result<(), FeedSessionError> {
        match self.status {
            ConnectionStatus::Closed => Err(FeedSessionError::Read(ReadError::Closed)),
            ConnectionStatus::ReaderStopped => {
                Err(FeedSessionError::Read(ReadError::WorkerStopped))
            }
            _ => Ok(()),
        }
    }
}
