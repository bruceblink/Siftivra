//! Bounded persistence primitives for validated article-search history.

use rusqlite::{OptionalExtension, params};

use super::{
    CacheWriteOutcome, MAX_HISTORY_KEY_LENGTH, MAX_HISTORY_LIMIT, MAX_HISTORY_PAYLOAD_BYTES,
    MAX_HISTORY_QUERY_UTF16, MAX_SCOPE_LENGTH, Storage, StorageError, valid_text,
};

/// Identity for one validated article-search snapshot.
///
/// `since_key` is a caller-provided normalized identity string. The storage
/// layer does not interpret LatestNews dates; it only bounds and preserves the
/// validated key so different search requests cannot share a row silently.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct HistorySearchScope {
    node_scope: String,
    api_scope: String,
    account_scope: String,
    profile: String,
    query: String,
    source_key: Option<String>,
    since_key: Option<String>,
    limit: u32,
}

/// Input values used to build a validated history-search scope.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistorySearchScopeInput {
    pub node_scope: String,
    pub api_scope: String,
    pub account_scope: String,
    pub profile: String,
    pub query: String,
    pub source_key: Option<String>,
    pub since_key: Option<String>,
    pub limit: u32,
}

impl HistorySearchScopeInput {
    pub fn new(
        node_scope: impl Into<String>,
        api_scope: impl Into<String>,
        account_scope: impl Into<String>,
        profile: impl Into<String>,
        query: impl Into<String>,
        limit: u32,
    ) -> Self {
        Self {
            node_scope: node_scope.into(),
            api_scope: api_scope.into(),
            account_scope: account_scope.into(),
            profile: profile.into(),
            query: query.into(),
            source_key: None,
            since_key: None,
            limit,
        }
    }

    pub fn with_source_key(mut self, source_key: impl Into<String>) -> Self {
        self.source_key = Some(source_key.into());
        self
    }

    pub fn with_since_key(mut self, since_key: impl Into<String>) -> Self {
        self.since_key = Some(since_key.into());
        self
    }
}

impl HistorySearchScope {
    pub fn new(input: HistorySearchScopeInput) -> Result<Self, StorageError> {
        let scope = Self {
            node_scope: input.node_scope,
            api_scope: input.api_scope,
            account_scope: input.account_scope,
            profile: input.profile,
            query: input.query,
            source_key: input.source_key,
            since_key: input.since_key,
            limit: input.limit,
        };
        if scope.valid() {
            return Ok(scope);
        }
        let error = if !(1..=MAX_HISTORY_LIMIT).contains(&scope.limit) {
            StorageError::InvalidHistoryLimit
        } else if !valid_history_query(&scope.query) {
            StorageError::InvalidHistoryQuery
        } else if scope
            .source_key
            .as_deref()
            .is_some_and(|value| !valid_history_key(value))
            || scope
                .since_key
                .as_deref()
                .is_some_and(|value| !valid_history_key(value))
        {
            StorageError::InvalidHistoryKey
        } else {
            StorageError::InvalidScope
        };
        Err(error)
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn source_key(&self) -> Option<&str> {
        self.source_key.as_deref()
    }

    pub fn since_key(&self) -> Option<&str> {
        self.since_key.as_deref()
    }

    pub fn limit(&self) -> u32 {
        self.limit
    }

    fn valid(&self) -> bool {
        [
            &self.node_scope,
            &self.api_scope,
            &self.account_scope,
            &self.profile,
        ]
        .into_iter()
        .all(|value| valid_text(value, MAX_SCOPE_LENGTH))
            && valid_history_query(&self.query)
            && self.source_key.as_deref().is_none_or(valid_history_key)
            && self.since_key.as_deref().is_none_or(valid_history_key)
            && (1..=MAX_HISTORY_LIMIT).contains(&self.limit)
    }
}

/// One bounded, validated article-search payload stored for a history scope.
/// The payload is opaque to storage and must be validated by the contract
/// layer before it is written.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HistorySearchSnapshot {
    pub scope: HistorySearchScope,
    pub fetched_at_ms: i64,
    pub payload: Vec<u8>,
    pub complete: bool,
}

impl Storage {
    pub fn put_history_search_snapshot(
        &mut self,
        scope: &HistorySearchScope,
        fetched_at_ms: i64,
        payload: &[u8],
        complete: bool,
    ) -> Result<CacheWriteOutcome, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if fetched_at_ms < 0 {
            return Err(StorageError::InvalidTimestamp);
        }
        if payload.len() > MAX_HISTORY_PAYLOAD_BYTES {
            return Err(StorageError::HistoryPayloadTooLarge);
        }

        let source_key = scope.source_key.as_deref().unwrap_or_default();
        let since_key = scope.since_key.as_deref().unwrap_or_default();
        self.write_transaction(|transaction| {
            let existing_complete: Option<bool> = transaction
                .query_row(
                    "SELECT complete FROM history_search_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND profile = ?4 AND query = ?5 AND source_key = ?6 AND since_key = ?7 AND page_limit = ?8",
                    params![
                        scope.node_scope,
                        scope.api_scope,
                        scope.account_scope,
                        scope.profile,
                        scope.query,
                        source_key,
                        since_key,
                        i64::from(scope.limit),
                    ],
                    |row| row.get::<_, i64>(0).map(|value| value != 0),
                )
                .optional()?;
            if !complete && existing_complete == Some(true) {
                return Ok(CacheWriteOutcome::RetainedComplete);
            }
            transaction.execute(
                "INSERT INTO history_search_snapshot (node_scope, api_scope, account_scope, profile, query, source_key, since_key, page_limit, fetched_at_ms, payload, complete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) ON CONFLICT(node_scope, api_scope, account_scope, profile, query, source_key, since_key, page_limit) DO UPDATE SET fetched_at_ms = excluded.fetched_at_ms, payload = excluded.payload, complete = excluded.complete",
                params![
                    scope.node_scope,
                    scope.api_scope,
                    scope.account_scope,
                    scope.profile,
                    scope.query,
                    source_key,
                    since_key,
                    i64::from(scope.limit),
                    fetched_at_ms,
                    payload,
                    i64::from(complete),
                ],
            )?;
            Ok(CacheWriteOutcome::Replaced)
        })
    }

    pub fn get_history_search_snapshot(
        &self,
        scope: &HistorySearchScope,
    ) -> Result<Option<HistorySearchSnapshot>, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let source_key = scope.source_key.as_deref().unwrap_or_default();
        let since_key = scope.since_key.as_deref().unwrap_or_default();
        self.connection
            .query_row(
                "SELECT fetched_at_ms, payload, complete FROM history_search_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND profile = ?4 AND query = ?5 AND source_key = ?6 AND since_key = ?7 AND page_limit = ?8",
                params![
                    scope.node_scope,
                    scope.api_scope,
                    scope.account_scope,
                    scope.profile,
                    scope.query,
                    source_key,
                    since_key,
                    i64::from(scope.limit),
                ],
                |row| {
                    Ok(HistorySearchSnapshot {
                        scope: scope.clone(),
                        fetched_at_ms: row.get(0)?,
                        payload: row.get(1)?,
                        complete: row.get::<_, i64>(2)? != 0,
                    })
                },
            )
            .optional()
            .map_err(StorageError::from)
    }

    pub fn remove_history_search_snapshot(
        &mut self,
        scope: &HistorySearchScope,
    ) -> Result<bool, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let source_key = scope.source_key.as_deref().unwrap_or_default();
        let since_key = scope.since_key.as_deref().unwrap_or_default();
        let changed = self.connection.execute(
            "DELETE FROM history_search_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND profile = ?4 AND query = ?5 AND source_key = ?6 AND since_key = ?7 AND page_limit = ?8",
            params![
                scope.node_scope,
                scope.api_scope,
                scope.account_scope,
                scope.profile,
                scope.query,
                source_key,
                since_key,
                i64::from(scope.limit),
            ],
        )?;
        Ok(changed == 1)
    }

    /// Removes this scope's snapshot only when its fetch time is older than
    /// `cutoff_fetched_at_ms`.
    ///
    /// The caller supplies the cutoff so this boundary does not select a
    /// product retention period or read a clock. A fetch time equal to the
    /// cutoff is retained. The operation is scoped to one validated search
    /// identity and runs in the same bounded write transaction as other
    /// storage mutations.
    pub fn expire_history_search_snapshot(
        &mut self,
        scope: &HistorySearchScope,
        cutoff_fetched_at_ms: i64,
    ) -> Result<bool, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if cutoff_fetched_at_ms < 0 {
            return Err(StorageError::InvalidTimestamp);
        }
        let source_key = scope.source_key.as_deref().unwrap_or_default();
        let since_key = scope.since_key.as_deref().unwrap_or_default();
        self.write_transaction(|transaction| {
            let changed = transaction.execute(
                "DELETE FROM history_search_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND profile = ?4 AND query = ?5 AND source_key = ?6 AND since_key = ?7 AND page_limit = ?8 AND fetched_at_ms < ?9",
                params![
                    scope.node_scope,
                    scope.api_scope,
                    scope.account_scope,
                    scope.profile,
                    scope.query,
                    source_key,
                    since_key,
                    i64::from(scope.limit),
                    cutoff_fetched_at_ms,
                ],
            )?;
            Ok(changed == 1)
        })
    }
}

fn valid_history_query(value: &str) -> bool {
    value == value.trim()
        && (1..=MAX_HISTORY_QUERY_UTF16).contains(&value.encode_utf16().count())
        && value.chars().all(|character| !character.is_control())
}

fn valid_history_key(value: &str) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value.chars().count() <= MAX_HISTORY_KEY_LENGTH
        && value.chars().all(|character| !character.is_control())
}
