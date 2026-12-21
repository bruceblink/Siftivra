//! Native SQLite storage primitives for S2.
//!
//! The crate owns a bounded schema, one connection, explicit write
//! transactions, and a versioned JSON export boundary. It migrates the
//! explicitly supported schema versions and rejects newer or unknown versions.
#![forbid(unsafe_code)]

mod export;
mod history;

pub use history::{HistorySearchScope, HistorySearchScopeInput, HistorySearchSnapshot};

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use rusqlite::{Connection, DEFAULT_NAME, ErrorCode, OptionalExtension, Transaction, params};
use zeroize::{Zeroize, ZeroizeOnDrop};

const SCHEMA_VERSION: i64 = 2;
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
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
static MIGRATION_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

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
    CachePayloadTooLarge,
    InvalidHistoryQuery,
    InvalidHistoryKey,
    InvalidHistoryLimit,
    HistoryPayloadTooLarge,
    Aborted,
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

/// One connection with WAL enabled and schema migration completed before it
/// is returned to the caller.
pub struct Storage {
    connection: Connection,
}

impl Storage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::open_connection(Connection::open(path)?, None)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::open_connection(Connection::open_in_memory()?, None)
    }

    /// Opens a SQLCipher database using a fixed-size key. A wrong key or a
    /// corrupt encrypted file fails before schema migration or WAL setup, so
    /// opening never rewrites an unreadable database.
    pub fn open_encrypted(path: impl AsRef<Path>, key: &StorageKey) -> Result<Self, StorageError> {
        let connection = Connection::open(path)?;
        Self::open_connection(connection, Some(key))
    }

    /// Opens an encrypted in-memory database for deterministic tests and
    /// isolated workers.
    pub fn open_in_memory_encrypted(key: &StorageKey) -> Result<Self, StorageError> {
        let connection = Connection::open_in_memory()?;
        Self::open_connection(connection, Some(key))
    }

    /// Rotates the key for an already opened SQLCipher database.
    ///
    /// The caller must persist the new key in its secure key provider before
    /// calling this method. A failed rekey is reported without exposing key
    /// material; the caller must keep the old key until the operation returns
    /// successfully and the database has been reopened and verified.
    pub fn rotate_encryption_key(&mut self, new_key: &StorageKey) -> Result<(), StorageError> {
        self.connection
            .key(DEFAULT_NAME, new_key.as_bytes(), true)
            .map_err(|_| StorageError::EncryptedDatabaseRejected)
    }

    /// Exports a versioned, deterministic JSON snapshot. The format is a
    /// portable S2 pre-layer. It remains a plaintext compatibility format and
    /// does not claim migration or crash-recovery guarantees.
    pub fn export_snapshot(&self) -> Result<Vec<u8>, StorageError> {
        export::export_snapshot(self)
    }

    /// Exports a SQLCipher database file, not a plaintext JSON envelope.
    ///
    /// The destination is created through a same-directory temporary file and
    /// is renamed into place only after a close/reopen export check succeeds.
    /// An existing destination is never replaced.
    pub fn export_encrypted_to(
        &self,
        destination: impl AsRef<Path>,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let snapshot = self.export_snapshot()?;
        write_encrypted_snapshot(&snapshot, destination.as_ref(), key)
    }

    /// Restores a SQLCipher database file into a new destination.
    ///
    /// The source must be a closed, quiescent SQLCipher file. It is copied
    /// without opening or mutating it. The destination must not exist; the
    /// copied file is opened with the supplied key and verified after a
    /// close/reopen before it is atomically renamed into place. A failed
    /// restore leaves the source and destination unchanged.
    pub fn restore_encrypted_from(
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let source = source.as_ref();
        let destination = destination.as_ref();
        if path_exists(destination)? {
            return Err(StorageError::DestinationExists);
        }
        ensure_restore_source_quiescent(source)?;

        let temporary = create_migration_temp_file(destination)?;
        let result = (|| {
            fs::copy(source, &temporary)?;
            verify_encrypted_file(&temporary, key)?;
            fs::rename(&temporary, destination)?;
            Ok(())
        })();
        if result.is_err() {
            cleanup_migration_temp(&temporary);
        }
        result
    }

    /// Validates and atomically replaces cache and reading tables from a
    /// versioned JSON snapshot. Invalid input leaves the current database
    /// unchanged.
    pub fn import_snapshot(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        export::import_snapshot(self, bytes)
    }

    /// Copies a plaintext database into a new encrypted database. The source
    /// is only read. The destination is created through a same-directory
    /// temporary file and is renamed into place only after a close/reopen
    /// export check succeeds.
    pub fn migrate_plaintext_to_encrypted(
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let source = source.as_ref();
        let destination = destination.as_ref();
        if path_exists(destination)? {
            return Err(StorageError::DestinationExists);
        }

        let snapshot = {
            let source_storage = Self::open(source)?;
            source_storage.export_snapshot()?
        };
        write_encrypted_snapshot(&snapshot, destination, key)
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

    pub fn put_cache_snapshot(
        &mut self,
        scope: &StorageScope,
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
        if payload.len() > MAX_CACHE_PAYLOAD_BYTES {
            return Err(StorageError::CachePayloadTooLarge);
        }

        let scope = scope.clone();
        self.write_transaction(|transaction| {
            let existing_complete: Option<bool> = transaction
                .query_row(
                    "SELECT complete FROM cache_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND query_fingerprint = ?4",
                    params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint],
                    |row| row.get::<_, i64>(0).map(|value| value != 0),
                )
                .optional()?;
            if !complete && existing_complete == Some(true) {
                return Ok(CacheWriteOutcome::RetainedComplete);
            }
            transaction.execute(
                "INSERT INTO cache_snapshot (node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(node_scope, api_scope, account_scope, query_fingerprint) DO UPDATE SET fetched_at_ms = excluded.fetched_at_ms, payload = excluded.payload, complete = excluded.complete",
                params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint, fetched_at_ms, payload, i64::from(complete)],
            )?;
            Ok(CacheWriteOutcome::Replaced)
        })
    }

    pub fn get_cache_snapshot(
        &self,
        scope: &StorageScope,
    ) -> Result<Option<CacheSnapshot>, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        self.connection
            .query_row(
                "SELECT fetched_at_ms, payload, complete FROM cache_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND query_fingerprint = ?4",
                params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint],
                |row| {
                    Ok(CacheSnapshot {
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

    pub fn remove_cache_snapshot(&mut self, scope: &StorageScope) -> Result<bool, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let changed = self.connection.execute(
            "DELETE FROM cache_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND query_fingerprint = ?4",
            params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint],
        )?;
        Ok(changed == 1)
    }

    pub fn set_reading_state(
        &mut self,
        scope: &StorageScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
            return Err(StorageError::InvalidArticleKey);
        }
        if updated_at_ms < 0 {
            return Err(StorageError::InvalidTimestamp);
        }
        self.write_transaction(|transaction| {
            if let Some(status) = status.as_stored() {
                transaction.execute(
                    "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(node_scope, account_scope, profile, article_key) DO UPDATE SET status = excluded.status, updated_at_ms = excluded.updated_at_ms",
                    params![scope.node_scope, scope.account_scope, scope.profile, article_key, status, updated_at_ms],
                )?;
            } else {
                transaction.execute(
                    "DELETE FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                    params![scope.node_scope, scope.account_scope, scope.profile, article_key],
                )?;
            }
            Ok(())
        })
    }

    pub fn get_reading_state(
        &self,
        scope: &StorageScope,
        article_key: &str,
    ) -> Result<ReadingStatus, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
            return Err(StorageError::InvalidArticleKey);
        }
        self.connection
            .query_row(
                "SELECT status FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                params![scope.node_scope, scope.account_scope, scope.profile, article_key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map(|status| status.and_then(|status| ReadingStatus::from_stored(&status)).unwrap_or(ReadingStatus::Unread))
            .map_err(StorageError::from)
    }

    /// Lists one scope's reading states in stable article-key order.
    ///
    /// The result is bounded so a worker cannot allocate without limit while
    /// hydrating a desktop profile. Invalid rows are rejected at this boundary.
    pub fn list_reading_states(
        &self,
        scope: &StorageScope,
    ) -> Result<Vec<ReadingStateRecord>, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let limit =
            i64::try_from(MAX_READING_STATES + 1).expect("reading state bound fits SQLite integer");
        let mut statement = self.connection.prepare(
            "SELECT article_key, status, updated_at_ms FROM reading_state \
             WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 \
             ORDER BY article_key LIMIT ?4",
        )?;
        let rows = statement.query_map(
            params![scope.node_scope, scope.account_scope, scope.profile, limit],
            |row| {
                let article_key: String = row.get(0)?;
                let status: String = row.get(1)?;
                let updated_at_ms: i64 = row.get(2)?;
                Ok((article_key, status, updated_at_ms))
            },
        )?;
        let mut records = Vec::new();
        for row in rows {
            let (article_key, status, updated_at_ms) = row?;
            if !valid_text(&article_key, MAX_ARTICLE_KEY_LENGTH) || updated_at_ms < 0 {
                return Err(StorageError::InvalidArticleKey);
            }
            let status =
                ReadingStatus::from_stored(&status).ok_or(StorageError::InvalidReadingStatus)?;
            records.push(ReadingStateRecord {
                article_key,
                status,
                updated_at_ms,
            });
        }
        if records.len() > MAX_READING_STATES {
            return Err(StorageError::ExportTooLarge);
        }
        Ok(records)
    }

    pub fn remove_reading_state(
        &mut self,
        scope: &StorageScope,
        article_key: &str,
    ) -> Result<bool, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
            return Err(StorageError::InvalidArticleKey);
        }
        let changed = self.connection.execute(
            "DELETE FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
            params![scope.node_scope, scope.account_scope, scope.profile, article_key],
        )?;
        Ok(changed == 1)
    }

    fn write_transaction<F, T>(&mut self, operation: F) -> Result<T, StorageError>
    where
        F: FnOnce(&Transaction<'_>) -> Result<T, StorageError>,
    {
        let transaction = self.connection.transaction()?;
        let value = operation(&transaction)?;
        transaction.commit()?;
        Ok(value)
    }

    fn open_connection(
        mut connection: Connection,
        key: Option<&StorageKey>,
    ) -> Result<Self, StorageError> {
        if let Some(key) = key {
            connection
                .key(DEFAULT_NAME, key.as_bytes(), false)
                .map_err(|error| map_encrypted_open_error(StorageError::Sqlite(error)))?;
        }
        match ensure_supported_schema(&connection) {
            Ok(()) => {}
            Err(error) if key.is_some() => return Err(map_encrypted_open_error(error)),
            Err(error) => return Err(error),
        }
        migrate(&mut connection)?;
        configure_connection(&connection, key.is_some())?;
        Ok(Self { connection })
    }
}

/// Converts only database-format failures into the public encrypted rejection.
/// I/O, full-disk, permission, and locking errors remain actionable SQLite
/// errors instead of being misreported as a bad key.
fn map_encrypted_open_error(error: StorageError) -> StorageError {
    match error {
        StorageError::Sqlite(rusqlite::Error::SqliteFailure(failure, _))
            if matches!(
                failure.code,
                ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase
            ) =>
        {
            StorageError::EncryptedDatabaseRejected
        }
        other => other,
    }
}

fn configure_connection(connection: &Connection, encrypted: bool) -> Result<(), StorageError> {
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    // SQLCipher WAL frames can remain partially written after ENOSPC. A
    // rollback journal lets SQLite discard the failed transaction and reopen
    // the encrypted main database after space is restored. Plaintext storage
    // keeps the existing WAL behavior for its cross-process cache readers.
    let journal_mode = if encrypted { "DELETE" } else { "WAL" };
    connection.pragma_update(None, "journal_mode", journal_mode)?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    Ok(())
}

fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
    ensure_supported_schema(connection)?;
    let transaction = connection.transaction()?;
    transaction.execute_batch(SCHEMA_SQL)?;
    transaction.execute(
        "INSERT OR IGNORE INTO schema_version (version, applied_at_ms) VALUES (?1, CAST(strftime('%s','now') AS INTEGER) * 1000)",
        params![SCHEMA_VERSION],
    )?;
    transaction.commit()?;
    Ok(())
}

/// Refuse a database whose declared schema is outside the implementation's
/// supported boundary before connection configuration can mutate it. Any
/// migration must be implemented explicitly instead of opening the database
/// through the current table assumptions.
fn ensure_supported_schema(connection: &Connection) -> Result<(), StorageError> {
    let has_schema_table: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_version')",
        [],
        |row| row.get(0),
    )?;
    if !has_schema_table {
        return Ok(());
    }

    let version: Option<i64> =
        connection.query_row("SELECT MAX(version) FROM schema_version", [], |row| {
            row.get(0)
        })?;
    if let Some(version) = version
        && !(MIN_SUPPORTED_SCHEMA_VERSION..=SCHEMA_VERSION).contains(&version)
    {
        return Err(StorageError::UnsupportedSchemaVersion { version });
    }
    Ok(())
}

fn valid_text(value: &str, max_length: usize) -> bool {
    !value.is_empty()
        && value == value.trim()
        && value.chars().count() <= max_length
        && value
            .chars()
            .all(|character| !character.is_control() && !character.is_whitespace())
}

fn path_exists(path: &Path) -> Result<bool, StorageError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(StorageError::Io(error)),
    }
}

fn create_migration_temp_file(destination: &Path) -> Result<PathBuf, StorageError> {
    let directory = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let process = std::process::id();
    loop {
        let sequence = MIGRATION_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = directory.join(format!(".siftivra-migration-{process}-{sequence}.sqlite"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => {
                drop(file);
                return Ok(temporary);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(StorageError::Io(error)),
        }
    }
}

fn cleanup_migration_temp(path: &Path) {
    let _ = fs::remove_file(path);
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = fs::remove_file(sqlite_sidecar_path(path, suffix));
    }
}

fn sqlite_sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut sidecar = path.as_os_str().to_os_string();
    sidecar.push(suffix);
    PathBuf::from(sidecar)
}

fn ensure_restore_source_quiescent(source: &Path) -> Result<(), StorageError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        if path_exists(&sqlite_sidecar_path(source, suffix))? {
            return Err(StorageError::RestoreSourceNotQuiescent);
        }
    }
    Ok(())
}

fn verify_encrypted_file(path: &Path, key: &StorageKey) -> Result<(), StorageError> {
    let snapshot = {
        let encrypted = Storage::open_encrypted(path, key)?;
        encrypted.export_snapshot()?
    };
    verify_encrypted_snapshot(path, key, &snapshot)
}

fn verify_encrypted_snapshot(
    path: &Path,
    key: &StorageKey,
    expected: &[u8],
) -> Result<(), StorageError> {
    let encrypted = Storage::open_encrypted(path, key)?;
    if encrypted.export_snapshot()? != expected {
        return Err(StorageError::MigrationVerificationFailed);
    }
    drop(encrypted);

    let reopened = Storage::open_encrypted(path, key)?;
    if reopened.export_snapshot()? != expected {
        return Err(StorageError::MigrationVerificationFailed);
    }
    Ok(())
}

fn write_encrypted_snapshot(
    snapshot: &[u8],
    destination: &Path,
    key: &StorageKey,
) -> Result<(), StorageError> {
    if path_exists(destination)? {
        return Err(StorageError::DestinationExists);
    }

    let temporary = create_migration_temp_file(destination)?;
    let result = (|| {
        {
            let mut encrypted = Storage::open_encrypted(&temporary, key)?;
            encrypted.import_snapshot(snapshot)?;
        }

        verify_encrypted_snapshot(&temporary, key, snapshot)?;
        fs::rename(&temporary, destination)?;
        Ok(())
    })();
    if result.is_err() {
        cleanup_migration_temp(&temporary);
    }
    result
}

#[cfg(test)]
mod export_version_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod tests;
