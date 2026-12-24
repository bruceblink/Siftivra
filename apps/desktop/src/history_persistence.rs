//! Bounded persistence for explicitly opted-in article-search snapshots.
//!
//! The adapter owns the storage boundary for validated article-search JSON. It
//! does not perform network I/O, and it rejects payloads that no longer satisfy
//! the request contract before they reach SQLite.

use std::fmt;
use std::path::Path;

use siftivra_api::{ArticleSearchRequest, RemoteNodeIdentity};
use siftivra_contract::{ArticleSearchResponse, HistoryValidationError, normalize_history_since};
use siftivra_storage::{
    CacheWriteOutcome, HistorySearchScope, HistorySearchScopeInput, HistorySearchSnapshot, Storage,
    StorageError,
};

const NODE_SCOPE: &str = "desktop";
const ACCOUNT_SCOPE: &str = "local";
const PROFILE: &str = "default";
const NODE_API_SCOPE: &str = "latestnews-v1";

/// Identifies the service that supplied a history snapshot. Legacy entries
/// retain their original scope and are never inferred to belong to a node.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HistoryCacheLocation {
    Legacy(String),
    Node(RemoteNodeIdentity),
}

impl HistoryCacheLocation {
    pub(crate) fn base_url(&self) -> &str {
        match self {
            Self::Legacy(base_url) => base_url,
            Self::Node(identity) => identity.endpoint(),
        }
    }
}

impl From<String> for HistoryCacheLocation {
    fn from(base_url: String) -> Self {
        Self::Legacy(base_url)
    }
}

impl From<RemoteNodeIdentity> for HistoryCacheLocation {
    fn from(identity: RemoteNodeIdentity) -> Self {
        Self::Node(identity)
    }
}

impl From<&str> for HistoryCacheLocation {
    fn from(base_url: &str) -> Self {
        Self::Legacy(base_url.to_owned())
    }
}

impl From<&HistoryCacheLocation> for HistoryCacheLocation {
    fn from(location: &HistoryCacheLocation) -> Self {
        location.clone()
    }
}

#[derive(Debug)]
pub(crate) enum HistoryPersistenceError {
    Storage(StorageError),
    InvalidRequest,
    InvalidPayload,
}

impl fmt::Display for HistoryPersistenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Storage(error) => write!(formatter, "history storage error: {error:?}"),
            Self::InvalidRequest => formatter.write_str("history persistence request is invalid"),
            Self::InvalidPayload => formatter.write_str("history persistence payload is invalid"),
        }
    }
}

impl From<StorageError> for HistoryPersistenceError {
    fn from(error: StorageError) -> Self {
        Self::Storage(error)
    }
}

pub(crate) struct HistoryPersistence {
    storage: Storage,
}

impl HistoryPersistence {
    /// Opens the already paired main database without creating a replacement.
    pub(crate) fn open_existing(path: impl AsRef<Path>) -> Result<Self, HistoryPersistenceError> {
        Ok(Self {
            storage: Storage::open_existing(path).map_err(HistoryPersistenceError::Storage)?,
        })
    }

    #[cfg(test)]
    pub(crate) fn open(path: impl AsRef<Path>) -> Result<Self, HistoryPersistenceError> {
        Ok(Self {
            storage: Storage::open(path).map_err(HistoryPersistenceError::Storage)?,
        })
    }

    #[cfg(test)]
    pub(crate) fn hydrate(
        &self,
        location: impl Into<HistoryCacheLocation>,
        request: &ArticleSearchRequest,
    ) -> Result<Option<Vec<u8>>, HistoryPersistenceError> {
        let Some(snapshot) = self.read_complete_snapshot(&location.into(), request)? else {
            return Ok(None);
        };
        validate_payload(request, &snapshot.payload)?;
        Ok(Some(snapshot.payload))
    }

    /// Returns a complete stored snapshot and its persisted timestamp.
    /// The worker validates and converts the payload away from the UI thread.
    pub(crate) fn hydrate_with_timestamp(
        &self,
        location: &HistoryCacheLocation,
        request: &ArticleSearchRequest,
    ) -> Result<Option<(i64, Vec<u8>)>, HistoryPersistenceError> {
        let Some(snapshot) = self.read_complete_snapshot(location, request)? else {
            return Ok(None);
        };
        Ok(Some((snapshot.fetched_at_ms, snapshot.payload)))
    }

    fn read_complete_snapshot(
        &self,
        location: &HistoryCacheLocation,
        request: &ArticleSearchRequest,
    ) -> Result<Option<HistorySearchSnapshot>, HistoryPersistenceError> {
        let scope = history_scope(location, request)?;
        let Some(snapshot) = self
            .storage
            .get_history_search_snapshot(&scope)
            .map_err(HistoryPersistenceError::Storage)?
        else {
            return Ok(None);
        };
        if !snapshot.complete {
            return Ok(None);
        }
        Ok(Some(snapshot))
    }

    pub(crate) fn save(
        &mut self,
        location: impl Into<HistoryCacheLocation>,
        request: &ArticleSearchRequest,
        fetched_at_ms: i64,
        payload: &[u8],
    ) -> Result<CacheWriteOutcome, HistoryPersistenceError> {
        validate_payload(request, payload)?;
        let scope = history_scope(location, request)?;
        self.storage
            .put_history_search_snapshot(&scope, fetched_at_ms, payload, true)
            .map_err(HistoryPersistenceError::Storage)
    }
}

pub(crate) fn history_scope(
    location: impl Into<HistoryCacheLocation>,
    request: &ArticleSearchRequest,
) -> Result<HistorySearchScope, HistoryPersistenceError> {
    let location = location.into();
    let (node_scope, api_scope) = match &location {
        HistoryCacheLocation::Legacy(base_url) => {
            let base_url = base_url.trim();
            if base_url.is_empty() || base_url != base_url.trim_end_matches('/') {
                return Err(HistoryPersistenceError::InvalidRequest);
            }
            (NODE_SCOPE.to_owned(), base_url)
        }
        HistoryCacheLocation::Node(identity) => (identity.scope_key(), NODE_API_SCOPE),
    };
    let limit =
        u32::try_from(request.limit).map_err(|_| HistoryPersistenceError::InvalidRequest)?;
    let mut input = HistorySearchScopeInput::new(
        node_scope,
        api_scope,
        ACCOUNT_SCOPE,
        PROFILE,
        request.query.trim(),
        limit,
    );
    if let Some(source_id) = request.source_id.as_deref() {
        let source_id = source_id.trim();
        if source_id.is_empty() {
            return Err(HistoryPersistenceError::InvalidRequest);
        }
        input = input.with_source_key(source_id);
    }
    if let Some(since) = request.since.as_ref() {
        let since = normalize_history_since(since)
            .and_then(|value| value.as_u64())
            .map(|value| value.to_string())
            .ok_or(HistoryPersistenceError::InvalidRequest)?;
        input = input.with_since_key(since);
    }
    HistorySearchScope::new(input).map_err(HistoryPersistenceError::Storage)
}

fn validate_payload(
    request: &ArticleSearchRequest,
    payload: &[u8],
) -> Result<ArticleSearchResponse, HistoryPersistenceError> {
    let response = serde_json::from_slice::<ArticleSearchResponse>(payload)
        .map_err(|_| HistoryPersistenceError::InvalidPayload)?;
    response
        .validate(request)
        .map_err(|_: HistoryValidationError| HistoryPersistenceError::InvalidPayload)?;
    Ok(response)
}
