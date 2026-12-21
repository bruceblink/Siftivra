use super::*;
use rusqlite::{Connection, DEFAULT_NAME, ErrorCode, Transaction, params};
use std::path::Path;
use std::time::Duration;

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

impl Storage {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        Self::open_connection(Connection::open(path)?, None)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        Self::open_connection(Connection::open_in_memory()?, None)
    }

    /// Opens a SQLCipher database using a fixed-size key. A wrong key or a
    /// corrupt encrypted file fails before schema migration or journal setup, so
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
            .map_err(|error| map_encrypted_rekey_error(StorageError::Sqlite(error)))
    }

    pub(crate) fn write_transaction<F, T>(&mut self, operation: F) -> Result<T, StorageError>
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
pub(crate) fn map_encrypted_open_error(error: StorageError) -> StorageError {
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

/// Keeps actionable SQLite failures from a SQLCipher rekey operation visible.
/// Only database-format failures mean that the encrypted database cannot be
/// accepted; disk-full, locking, and I/O failures still need their original
/// error class for recovery handling.
pub(crate) fn map_encrypted_rekey_error(error: StorageError) -> StorageError {
    map_encrypted_open_error(error)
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
