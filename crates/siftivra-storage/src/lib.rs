//! Native SQLite storage primitives for S2.
//!
//! The crate owns a bounded schema, one connection, explicit write
//! transactions, and a versioned JSON export boundary. It migrates the
//! explicitly supported schema versions and rejects newer or unknown versions.
#![forbid(unsafe_code)]

mod cache;
mod connection;
mod encrypted_file;
mod export;
mod history;
mod outbox;
mod pair_backup;
#[cfg(unix)]
mod pair_reset;
#[cfg(unix)]
mod pair_restore;
mod reading;

pub use history::{HistorySearchScope, HistorySearchScopeInput, HistorySearchSnapshot};
pub use outbox::{
    OutboxAdmission, ReadingAcknowledgeOutcome, ReadingApplyOutcome, ReadingOutbox,
    ReadingOutboxOperation,
};
pub use pair_backup::{ReadingPairBackup, ReadingPairBackupManifest};
#[cfg(unix)]
pub use pair_restore::{PairRecoveryChoice, PairRecoveryOutcome};

use rusqlite::Connection;
use zeroize::{Zeroize, ZeroizeOnDrop};

const SCHEMA_VERSION: i64 = 4;
pub const STORAGE_KEY_BYTES: usize = 32;
const MIN_SUPPORTED_SCHEMA_VERSION: i64 = 1;
const MAX_SCOPE_LENGTH: usize = 160;
const MAX_ARTICLE_KEY_LENGTH: usize = 512;
const MAX_CACHE_PAYLOAD_BYTES: usize = 25 * 1024 * 1024;
const MAX_READING_STATES: usize = 100_000;
const MAX_HISTORY_QUERY_UTF16: usize = 256;
const MAX_HISTORY_KEY_LENGTH: usize = 256;
const MAX_HISTORY_PAYLOAD_BYTES: usize = 25 * 1024 * 1024;
const MAX_HISTORY_SNAPSHOTS: usize = 100_000;
const MAX_HISTORY_LIMIT: u32 = 100;
const SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS schema_version (
    version INTEGER PRIMARY KEY,
    applied_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS cache_snapshot (
    node_scope TEXT NOT NULL,
    api_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    query_fingerprint TEXT NOT NULL,
    fetched_at_ms INTEGER NOT NULL CHECK (fetched_at_ms >= 0),
    payload BLOB NOT NULL,
    complete INTEGER NOT NULL CHECK (complete IN (0, 1)),
    PRIMARY KEY (node_scope, api_scope, account_scope, query_fingerprint)
);

CREATE TABLE IF NOT EXISTS reading_state (
    node_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    profile TEXT NOT NULL,
    article_key TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('read', 'saved', 'hidden')),
    updated_at_ms INTEGER NOT NULL CHECK (updated_at_ms >= 0),
    PRIMARY KEY (node_scope, account_scope, profile, article_key)
);

CREATE INDEX IF NOT EXISTS reading_state_scope_idx
    ON reading_state (node_scope, account_scope, profile);

CREATE TABLE IF NOT EXISTS reading_pairing (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    origin_id TEXT NOT NULL,
    pairing_epoch INTEGER NOT NULL CHECK (pairing_epoch > 0)
);

CREATE TABLE IF NOT EXISTS reading_state_revision (
    node_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    profile TEXT NOT NULL,
    article_key TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    operation_id TEXT NOT NULL,
    envelope BLOB NOT NULL,
    PRIMARY KEY (node_scope, account_scope, profile, article_key)
);

CREATE TABLE IF NOT EXISTS reading_operation_receipt (
    operation_id TEXT PRIMARY KEY,
    envelope BLOB NOT NULL,
    applied_at_ms INTEGER NOT NULL CHECK (applied_at_ms >= 0),
    node_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    profile TEXT NOT NULL,
    article_key TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS history_search_snapshot (
    node_scope TEXT NOT NULL,
    api_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    profile TEXT NOT NULL,
    query TEXT NOT NULL,
    source_key TEXT NOT NULL,
    since_key TEXT NOT NULL,
    page_limit INTEGER NOT NULL CHECK (page_limit BETWEEN 1 AND 100),
    fetched_at_ms INTEGER NOT NULL CHECK (fetched_at_ms >= 0),
    payload BLOB NOT NULL,
    complete INTEGER NOT NULL CHECK (complete IN (0, 1)),
    PRIMARY KEY (
        node_scope, api_scope, account_scope, profile,
        query, source_key, since_key, page_limit
    )
);

CREATE INDEX IF NOT EXISTS history_search_snapshot_scope_idx
    ON history_search_snapshot (node_scope, api_scope, account_scope, profile);
"#;

/// Errors returned by the storage boundary.
#[derive(Debug)]
pub enum StorageError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    InvalidEncryptionKeyLength { expected: usize, actual: usize },
    EncryptedDatabaseRejected,
    DestinationExists,
    MigrationVerificationFailed,
    RestoreSourceNotQuiescent,
    UnsupportedSchemaVersion { version: i64 },
    ExportDecode,
    ExportUnsupportedVersion { version: u32 },
    ExportInvalid,
    ExportTooLarge,
    InvalidScope,
    InvalidArticleKey,
    InvalidTimestamp,
    InvalidReadingStatus,
    OutboxUnsafePath,
    OutboxAclCheckFailed,
    OutboxBusy,
    OutboxPairMismatch,
    OutboxCapacity,
    OutboxEnvelopeTooLarge,
    OutboxPayloadTooLarge,
    OutboxDiskBudgetExceeded,
    OutboxOperationConflict,
    OutboxReceiptMissing,
    OutboxPendingExport,
    OutboxStaleRevision,
    OutboxInvalidOperation,
    OutboxRandomSource,
    OutboxPairedExportRequired,
    OutboxPairedImportRequired,
    OutboxUnsupportedPlatform,
    OutboxUnknownResolutionRequired,
    OutboxUnknownRetryNotCurrentSession,
    PairedReadingMutationRequiresOutbox,
    OutboxPairBackupInvalid,
    OutboxPairResetFailed { backup_path: std::path::PathBuf },
    CachePayloadTooLarge,
    InvalidHistoryQuery,
    InvalidHistoryKey,
    InvalidHistoryLimit,
    HistoryPayloadTooLarge,
    Aborted,
}

impl StorageError {
    /// Returns whether SQLite rejected an operation because of a lock.
    pub fn is_database_busy(&self) -> bool {
        matches!(self, Self::Sqlite(rusqlite::Error::SqliteFailure(code, _))
            if matches!(code.code, rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked))
    }

    /// Returns whether SQLite reported an unavailable database file or lock.
    pub fn is_database_unavailable(&self) -> bool {
        matches!(
            self,
            Self::Sqlite(rusqlite::Error::SqliteFailure(code, _))
                if matches!(
                    code.code,
                    rusqlite::ErrorCode::DatabaseBusy
                        | rusqlite::ErrorCode::DatabaseLocked
                        | rusqlite::ErrorCode::ReadOnly
                        | rusqlite::ErrorCode::SystemIoFailure
                        | rusqlite::ErrorCode::DiskFull
                        | rusqlite::ErrorCode::CannotOpen
                        | rusqlite::ErrorCode::PermissionDenied
                )
        )
    }
}

/// A fixed-size SQLCipher key. The key bytes are zeroized when the value is
/// dropped and are never included in debug output or storage errors.
#[derive(Clone, Eq, PartialEq, Zeroize, ZeroizeOnDrop)]
pub struct StorageKey([u8; STORAGE_KEY_BYTES]);

impl std::fmt::Debug for StorageKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("StorageKey(REDACTED)")
    }
}

impl StorageKey {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, StorageError> {
        let key = <[u8; STORAGE_KEY_BYTES]>::try_from(bytes).map_err(|_| {
            StorageError::InvalidEncryptionKeyLength {
                expected: STORAGE_KEY_BYTES,
                actual: bytes.len(),
            }
        })?;
        Ok(Self(key))
    }

    pub(crate) fn as_bytes(&self) -> &[u8; STORAGE_KEY_BYTES] {
        &self.0
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl From<std::io::Error> for StorageError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// The complete identity used by cache and reading queries.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct StorageScope {
    node_scope: String,
    api_scope: String,
    account_scope: String,
    profile: String,
    query_fingerprint: String,
}

impl StorageScope {
    pub fn new(
        node_scope: impl Into<String>,
        api_scope: impl Into<String>,
        account_scope: impl Into<String>,
        profile: impl Into<String>,
        query_fingerprint: impl Into<String>,
    ) -> Result<Self, StorageError> {
        let scope = Self {
            node_scope: node_scope.into(),
            api_scope: api_scope.into(),
            account_scope: account_scope.into(),
            profile: profile.into(),
            query_fingerprint: query_fingerprint.into(),
        };
        scope
            .valid()
            .then_some(scope)
            .ok_or(StorageError::InvalidScope)
    }

    pub fn node_scope(&self) -> &str {
        &self.node_scope
    }

    pub fn api_scope(&self) -> &str {
        &self.api_scope
    }

    pub fn account_scope(&self) -> &str {
        &self.account_scope
    }

    pub fn profile(&self) -> &str {
        &self.profile
    }

    pub fn query_fingerprint(&self) -> &str {
        &self.query_fingerprint
    }

    fn valid(&self) -> bool {
        [
            &self.node_scope,
            &self.api_scope,
            &self.account_scope,
            &self.profile,
            &self.query_fingerprint,
        ]
        .into_iter()
        .all(|value| valid_text(value, MAX_SCOPE_LENGTH))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CacheSnapshot {
    pub scope: StorageScope,
    pub fetched_at_ms: i64,
    pub payload: Vec<u8>,
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CacheWriteOutcome {
    Replaced,
    RetainedComplete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingStatus {
    Read,
    Saved,
    Hidden,
    Unread,
}

/// One bounded reading-state row returned by the storage adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingStateRecord {
    pub article_key: String,
    pub status: ReadingStatus,
    pub updated_at_ms: i64,
}

impl ReadingStatus {
    fn as_stored(self) -> Option<&'static str> {
        match self {
            Self::Read => Some("read"),
            Self::Saved => Some("saved"),
            Self::Hidden => Some("hidden"),
            Self::Unread => None,
        }
    }

    fn from_stored(value: &str) -> Option<Self> {
        match value {
            "read" => Some(Self::Read),
            "saved" => Some(Self::Saved),
            "hidden" => Some(Self::Hidden),
            _ => None,
        }
    }
}

/// One connection with the configured journal mode and schema migration
/// completed before it is returned to the caller.
pub struct Storage {
    connection: Connection,
}

impl Storage {
    /// Exports a versioned, deterministic JSON snapshot. The format is a
    /// portable S2 pre-layer. It remains a plaintext compatibility format and
    /// does not claim migration or crash-recovery guarantees.
    pub fn export_snapshot(&self) -> Result<Vec<u8>, StorageError> {
        if self.read_pairing()?.is_some() {
            return Err(StorageError::OutboxPairedExportRequired);
        }
        export::export_snapshot(self)
    }

    /// Validates and atomically replaces cache and reading tables from a
    /// versioned JSON snapshot. Invalid input leaves the current database
    /// unchanged.
    pub fn import_snapshot(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        if self.read_pairing()?.is_some() {
            return Err(StorageError::OutboxPairedImportRequired);
        }
        export::import_snapshot(self, bytes)
    }

    pub fn journal_mode(&self) -> Result<String, StorageError> {
        self.connection
            .pragma_query_value(None, "journal_mode", |row| row.get(0))
            .map_err(StorageError::from)
    }

    pub fn schema_version(&self) -> Result<i64, StorageError> {
        self.connection
            .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
                row.get(0)
            })
            .map_err(StorageError::from)
    }
}

#[cfg(test)]
pub(crate) use connection::{map_encrypted_open_error, map_encrypted_rekey_error};
#[cfg(test)]
pub(crate) use encrypted_file::sqlite_sidecar_path;

fn valid_text(value: &str, max_length: usize) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value.chars().count() <= max_length
        && value
            .chars()
            .all(|character| !character.is_control() && !character.is_whitespace())
}

#[cfg(test)]
mod encrypted_storage_tests;
#[cfg(test)]
mod export_version_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod migration_publish_tests;
#[cfg(all(test, unix))]
mod migration_recovery_tests;
#[cfg(all(test, unix))]
mod outbox_acceptance_tests;
#[cfg(all(test, unix))]
mod outbox_integrity_tests;
#[cfg(all(test, unix))]
mod outbox_tests;
#[cfg(all(test, unix))]
mod pair_recovery_tests;
#[cfg(test)]
mod reading_scope_tests;
#[cfg(test)]
mod recovery_tests;
#[cfg(all(test, unix))]
mod s2p1_review_tests;
#[cfg(all(test, unix))]
mod sigkill_recovery_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
