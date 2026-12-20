//! Native SQLite storage primitives for S2.
//!
//! The crate owns a bounded schema, one connection, and explicit write
//! transactions. It does not define export formats or claim crash recovery
//! until those layers add their own validation and failure tests.
#![forbid(unsafe_code)]

mod export;

use std::path::Path;
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, Transaction, params};

const SCHEMA_VERSION: i64 = 1;
const MAX_SCOPE_LENGTH: usize = 160;
const MAX_ARTICLE_KEY_LENGTH: usize = 512;
const MAX_CACHE_PAYLOAD_BYTES: usize = 25 * 1024 * 1024;
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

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
"#;

/// Errors returned by the storage boundary.
#[derive(Debug)]
pub enum StorageError {
    Sqlite(rusqlite::Error),
    ExportDecode,
    ExportUnsupportedVersion { version: u32 },
    ExportInvalid,
    ExportTooLarge,
    InvalidScope,
    InvalidArticleKey,
    InvalidTimestamp,
    InvalidReadingStatus,
    CachePayloadTooLarge,
    Aborted,
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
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
        let mut connection = Connection::open(path)?;
        configure_connection(&connection)?;
        migrate(&mut connection)?;
        Ok(Self { connection })
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let mut connection = Connection::open_in_memory()?;
        configure_connection(&connection)?;
        migrate(&mut connection)?;
        Ok(Self { connection })
    }

    /// Exports a versioned, deterministic JSON snapshot. The format is a
    /// portable S2 pre-layer; it is not encrypted and does not claim migration
    /// or crash-recovery guarantees.
    pub fn export_snapshot(&self) -> Result<Vec<u8>, StorageError> {
        export::export_snapshot(self)
    }

    /// Validates and atomically replaces cache and reading tables from a
    /// versioned JSON snapshot. Invalid input leaves the current database
    /// unchanged.
    pub fn import_snapshot(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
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
}

fn configure_connection(connection: &Connection) -> Result<(), StorageError> {
    connection.busy_timeout(BUSY_TIMEOUT)?;
    connection.pragma_update(None, "foreign_keys", true)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    Ok(())
}

fn migrate(connection: &mut Connection) -> Result<(), StorageError> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(SCHEMA_SQL)?;
    transaction.execute(
        "INSERT OR IGNORE INTO schema_version (version, applied_at_ms) VALUES (?1, CAST(strftime('%s','now') AS INTEGER) * 1000)",
        params![SCHEMA_VERSION],
    )?;
    transaction.commit()?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::fs::OpenOptions;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEMP_DATABASE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

    struct TempDatabase {
        path: PathBuf,
    }

    impl TempDatabase {
        fn new() -> Self {
            let timestamp = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock after epoch")
                .as_nanos();
            let process = std::process::id();
            loop {
                let sequence = TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "siftivra-storage-{process}-{timestamp}-{sequence}.sqlite"
                ));
                match OpenOptions::new().write(true).create_new(true).open(&path) {
                    Ok(file) => {
                        drop(file);
                        return Self { path };
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("create temporary database: {error}"),
                }
            }
        }
    }

    impl Drop for TempDatabase {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
            let _ = fs::remove_file(self.path.with_extension("sqlite-wal"));
            let _ = fs::remove_file(self.path.with_extension("sqlite-shm"));
        }
    }

    fn scope(node: &str, query: &str) -> StorageScope {
        StorageScope::new(node, "v1", "account", "profile", query).expect("valid scope")
    }

    #[test]
    fn wal_schema_and_reopen_are_idempotent() {
        let database = TempDatabase::new();
        {
            let storage = Storage::open(&database.path).expect("open storage");
            assert_eq!(storage.journal_mode().unwrap().to_ascii_lowercase(), "wal");
            assert_eq!(storage.schema_version().unwrap(), SCHEMA_VERSION);
        }
        let reopened = Storage::open(&database.path).expect("reopen storage");
        assert_eq!(reopened.schema_version().unwrap(), SCHEMA_VERSION);
        assert_eq!(reopened.journal_mode().unwrap().to_ascii_lowercase(), "wal");
    }

    #[test]
    fn cache_scope_isolation_and_incomplete_retention() {
        let database = TempDatabase::new();
        let mut storage = Storage::open(&database.path).unwrap();
        let first = scope("node-a", "feed");
        let second = scope("node-b", "feed");
        storage
            .put_cache_snapshot(&first, 10, b"complete", true)
            .unwrap();
        assert_eq!(
            storage
                .put_cache_snapshot(&first, 20, b"partial", false)
                .unwrap(),
            CacheWriteOutcome::RetainedComplete
        );
        assert_eq!(
            storage.get_cache_snapshot(&first).unwrap().unwrap().payload,
            b"complete"
        );
        storage
            .put_cache_snapshot(&second, 30, b"other", true)
            .unwrap();
        assert_eq!(
            storage
                .get_cache_snapshot(&second)
                .unwrap()
                .unwrap()
                .payload,
            b"other"
        );
        assert!(storage.remove_cache_snapshot(&first).unwrap());
        assert!(storage.get_cache_snapshot(&second).unwrap().is_some());
    }

    #[test]
    fn reading_state_persists_across_reopen_and_scope_isolation_holds() {
        let database = TempDatabase::new();
        let first = scope("node", "feed");
        let second = StorageScope::new("node", "v1", "other", "profile", "feed").unwrap();
        {
            let mut storage = Storage::open(&database.path).unwrap();
            storage
                .set_reading_state(&first, "article-1", ReadingStatus::Read, 100)
                .unwrap();
        }
        let mut reopened = Storage::open(&database.path).unwrap();
        assert_eq!(
            reopened.get_reading_state(&first, "article-1").unwrap(),
            ReadingStatus::Read
        );
        assert_eq!(
            reopened.get_reading_state(&second, "article-1").unwrap(),
            ReadingStatus::Unread
        );
        reopened
            .set_reading_state(&first, "article-1", ReadingStatus::Unread, 200)
            .unwrap();
        assert_eq!(
            reopened.get_reading_state(&first, "article-1").unwrap(),
            ReadingStatus::Unread
        );
    }

    #[test]
    fn failed_write_transaction_rolls_back_prior_statement() {
        let database = TempDatabase::new();
        let mut storage = Storage::open(&database.path).unwrap();
        let scope = scope("node", "feed");
        let error: Result<(), StorageError> = storage.write_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES ('node', 'account', 'profile', 'article', 'read', 1)",
                [],
            )?;
            Err(StorageError::Aborted)
        });
        assert!(matches!(error, Err(StorageError::Aborted)));
        assert_eq!(
            storage.get_reading_state(&scope, "article").unwrap(),
            ReadingStatus::Unread
        );
    }

    #[test]
    fn failed_write_transaction_is_absent_after_reopen() {
        let database = TempDatabase::new();
        let scope = scope("node", "feed");
        {
            let mut storage = Storage::open(&database.path).unwrap();
            let error: Result<(), StorageError> = storage.write_transaction(|transaction| {
                transaction.execute(
                    "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES ('node', 'account', 'profile', 'article', 'read', 1)",
                    [],
                )?;
                Err(StorageError::Aborted)
            });
            assert!(matches!(error, Err(StorageError::Aborted)));
        }

        let reopened = Storage::open(&database.path).unwrap();
        assert_eq!(
            reopened.get_reading_state(&scope, "article").unwrap(),
            ReadingStatus::Unread
        );
    }
}
