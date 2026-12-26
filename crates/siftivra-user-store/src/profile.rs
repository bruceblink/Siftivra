//! Creation and opening of a caller-selected, independent reading profile.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};

use crate::schema::{
    APPLICATION_ID, ARTICLE_SCHEMA, PREVIOUS_VERSION, READING_SCHEMA, SCHEMA_VERSION,
};
use crate::{READING_DB_FILE, ReadingStore, ReadingStoreError};

impl ReadingStore {
    /// Opens an existing profile without creating any files when it is missing.
    pub fn open_if_exists(profile_dir: impl AsRef<Path>) -> Result<Self, ReadingStoreError> {
        let path = profile_dir.as_ref();
        match fs::symlink_metadata(path) {
            Ok(_) => Self::open(path),
            Err(error) if error.kind() == ErrorKind::NotFound => Err(ReadingStoreError::NotFound),
            Err(_) => Err(ReadingStoreError::Io),
        }
    }

    /// Opens an existing profile or creates a new private profile and its parents.
    pub fn open_or_create(profile_dir: impl AsRef<Path>) -> Result<Self, ReadingStoreError> {
        let path = profile_dir.as_ref();
        match Self::open_if_exists(path) {
            Ok(store) => return Ok(store),
            Err(ReadingStoreError::NotFound) => {}
            Err(error) => return Err(error),
        }
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            let mut builder = DirBuilder::new();
            builder.recursive(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            builder.create(parent).map_err(|_| ReadingStoreError::Io)?;
        }
        match Self::create(path) {
            Err(ReadingStoreError::AlreadyExists) => Self::open(path),
            result => result,
        }
    }

    /// Creates a new private profile directory. Its parent must already exist.
    /// A failed initialization leaves the new directory in place for inspection.
    pub fn create(profile_dir: impl AsRef<Path>) -> Result<Self, ReadingStoreError> {
        let profile_dir = profile_dir.as_ref();
        let mut builder = DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(profile_dir).map_err(|error| {
            if error.kind() == ErrorKind::AlreadyExists {
                ReadingStoreError::AlreadyExists
            } else {
                ReadingStoreError::Io
            }
        })?;
        let path = fs::canonicalize(profile_dir)
            .map_err(|_| ReadingStoreError::Io)?
            .join(READING_DB_FILE);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        drop(options.open(&path).map_err(|_| ReadingStoreError::Io)?);

        let mut connection = connect(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        configure(&connection)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute_batch(ARTICLE_SCHEMA)?;
        transaction.execute_batch(READING_SCHEMA)?;
        transaction.pragma_update(None, "application_id", APPLICATION_ID)?;
        transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        transaction
            .commit()
            .map_err(|_| ReadingStoreError::CommitUnknown)?;
        Ok(Self { connection })
    }

    /// Opens only an existing profile with the expected database markers.
    /// The read-only preflight precedes any journal configuration.
    pub fn open(profile_dir: impl AsRef<Path>) -> Result<Self, ReadingStoreError> {
        // Remove trailing separators and `.` before checking the profile leaf.
        let profile_dir: PathBuf = profile_dir.as_ref().components().collect();
        validate_private_path(&profile_dir, true)?;
        let path = fs::canonicalize(&profile_dir)
            .map_err(|_| ReadingStoreError::Io)?
            .join(READING_DB_FILE);
        validate_private_path(&path, false)?;

        let preflight = connect(&path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        verify_markers(&preflight)?;
        drop(preflight);
        let connection = connect(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        verify_markers(&connection)?;
        configure(&connection)?;
        Ok(Self { connection })
    }

    /// Explicitly upgrades a verified independent reading profile in one
    /// transaction. Opening a profile never upgrades it.
    pub fn upgrade(profile_dir: impl AsRef<Path>) -> Result<(), ReadingStoreError> {
        let mut store = Self::open(profile_dir)?;
        let tx = store
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        match verify_markers(&tx)? {
            SCHEMA_VERSION => return Ok(()),
            PREVIOUS_VERSION => {}
            _ => return Err(ReadingStoreError::WrongStore),
        }
        // Rename both tables so SQLite maintains their foreign-key references.
        // Copy into the new tables before removing the originals.
        tx.execute_batch(
            "ALTER TABLE receipts RENAME TO previous_receipts;
             ALTER TABLE decisions RENAME TO previous_decisions;",
        )?;
        tx.execute_batch(READING_SCHEMA)?;
        tx.execute_batch(
            "INSERT INTO decisions SELECT * FROM previous_decisions;
             INSERT INTO receipts SELECT * FROM previous_receipts;
             DROP TABLE previous_receipts;
             DROP TABLE previous_decisions;",
        )?;
        let invalid: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |row| row.get(0),
        )?;
        if invalid {
            return Err(ReadingStoreError::Database);
        }
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit().map_err(|_| ReadingStoreError::CommitUnknown)
    }
}

fn connect(path: &Path, mode: OpenFlags) -> Result<Connection, ReadingStoreError> {
    let flags = mode | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let connection = Connection::open_with_flags(path, flags).map_err(map_open_error)?;
    connection.busy_timeout(Duration::ZERO)?;
    Ok(connection)
}

fn map_open_error(error: rusqlite::Error) -> ReadingStoreError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => ReadingStoreError::WrongStore,
        _ => error.into(),
    }
}

fn verify_markers(connection: &Connection) -> Result<i32, ReadingStoreError> {
    let application_id: i32 = connection
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(map_open_error)?;
    let version: i32 = connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(map_open_error)?;
    if application_id != APPLICATION_ID || !matches!(version, PREVIOUS_VERSION | SCHEMA_VERSION) {
        return Err(ReadingStoreError::WrongStore);
    }
    Ok(version)
}

fn configure(connection: &Connection) -> Result<(), ReadingStoreError> {
    let mode: String = connection.query_row("PRAGMA journal_mode=WAL", [], |row| row.get(0))?;
    if mode != "wal" {
        return Err(ReadingStoreError::Database);
    }
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

fn validate_private_path(path: &Path, directory: bool) -> Result<(), ReadingStoreError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| ReadingStoreError::Io)?;
    if metadata.file_type().is_symlink()
        || (directory && !metadata.is_dir())
        || (!directory && !metadata.is_file())
    {
        return Err(ReadingStoreError::WrongStore);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(ReadingStoreError::WrongStore);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
