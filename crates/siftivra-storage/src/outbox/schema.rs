use super::*;
use rusqlite::{OpenFlags, TransactionBehavior};
use std::fs;
use std::path::Path;
use std::time::Duration;

const JOURNAL_HEADER_BUDGET: u64 = 64 * 1024;
const SQLITE_PAGE_RECORD_BYTES: u64 = 8;

const OUTBOX_SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS outbox_schema_version (
    version INTEGER PRIMARY KEY,
    applied_at_ms INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS outbox_pairing (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    origin_id TEXT NOT NULL,
    pairing_epoch INTEGER NOT NULL CHECK (pairing_epoch > 0)
);

CREATE TABLE IF NOT EXISTS outbox_revision (
    node_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    profile TEXT NOT NULL,
    article_key TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision > 0),
    operation_id TEXT NOT NULL,
    envelope BLOB NOT NULL,
    acknowledged INTEGER NOT NULL DEFAULT 0 CHECK (acknowledged IN (0, 1)),
    PRIMARY KEY (node_scope, account_scope, profile, article_key)
);

CREATE TABLE IF NOT EXISTS outbox_pending (
    operation_id TEXT PRIMARY KEY,
    revision INTEGER NOT NULL CHECK (revision > 0),
    node_scope TEXT NOT NULL,
    account_scope TEXT NOT NULL,
    profile TEXT NOT NULL,
    article_key TEXT NOT NULL,
    envelope BLOB NOT NULL,
    UNIQUE (node_scope, account_scope, profile, article_key)
);
"#;

pub(super) fn open(path: &Path) -> Result<Connection, StorageError> {
    path::create_outbox_file(path)?;
    open_connection(path, true)
}

pub(super) fn open_existing(path: &Path) -> Result<Connection, StorageError> {
    path::validate_private_file(path)?;
    open_connection(path, false)
}

fn open_connection(path: &Path, allow_initialize: bool) -> Result<Connection, StorageError> {
    path::validate_journal(path)?;
    let (file, identity) = path::open_verified(path)?;
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(map_open_error)?;
    path::verify_identity(path, identity)?;
    drop(file);
    connection.busy_timeout(Duration::ZERO)?;
    preflight_disk_budget(path)?;
    if !allow_initialize {
        validate_existing_database(&connection)?;
    }
    configure_sqlite(&connection).map_err(map_open_storage_error)?;
    initialize_schema(&connection, path).map_err(map_open_storage_error)?;
    verify_schema(&connection).map_err(map_open_storage_error)?;
    path::validate_private_file(path)?;
    path::validate_journal(path)?;
    check_disk_budget(&connection, path)?;
    Ok(connection)
}

fn validate_existing_database(connection: &Connection) -> Result<(), StorageError> {
    let page_size: i64 = connection
        .query_row("PRAGMA page_size", [], |row| row.get(0))
        .map_err(map_open_error)?;
    let journal_mode: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .map_err(map_open_error)?;
    let has_schema: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'outbox_schema_version')",
            [],
            |row| row.get(0),
        )
        .map_err(map_open_error)?;
    let version: Option<i64> = if has_schema {
        Some(
            connection
                .query_row(
                    "SELECT MAX(version) FROM outbox_schema_version",
                    [],
                    |row| row.get(0),
                )
                .map_err(map_open_error)?,
        )
    } else {
        None
    };
    if page_size != i64::try_from(OUTBOX_PAGE_SIZE).expect("page size fits SQLite integer")
        || !journal_mode.eq_ignore_ascii_case("delete")
        || version != Some(OUTBOX_SCHEMA_VERSION)
    {
        return Err(StorageError::OutboxInvalidOperation);
    }
    Ok(())
}

pub(super) fn lock_existing_for_restore(path: &Path) -> Result<Connection, StorageError> {
    path::validate_journal(path)?;
    let (file, identity) = path::open_verified(path)?;
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(map_open_error)?;
    path::verify_identity(path, identity)?;
    drop(file);
    connection.busy_timeout(Duration::ZERO)?;
    let page_size: i64 = connection
        .query_row("PRAGMA page_size", [], |row| row.get(0))
        .map_err(map_open_error)?;
    let journal_mode: String = connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .map_err(map_open_error)?;
    if page_size != i64::try_from(OUTBOX_PAGE_SIZE).expect("page size fits SQLite integer")
        || !journal_mode.eq_ignore_ascii_case("delete")
    {
        return Err(StorageError::OutboxInvalidOperation);
    }
    connection
        .pragma_update(None, "synchronous", "FULL")
        .map_err(map_open_error)?;
    check_disk_budget(&connection, path).map_err(map_open_storage_error)?;
    connection
        .pragma_update(None, "locking_mode", "EXCLUSIVE")
        .map_err(map_open_error)?;
    let locking_mode: String = connection
        .pragma_query_value(None, "locking_mode", |row| row.get(0))
        .map_err(map_open_error)?;
    if !locking_mode.eq_ignore_ascii_case("exclusive") {
        return Err(StorageError::OutboxBusy);
    }
    connection
        .execute_batch("BEGIN EXCLUSIVE;")
        .map_err(map_open_error)?;
    path::verify_identity(path, identity)?;
    Ok(connection)
}

fn configure_sqlite(connection: &Connection) -> Result<(), StorageError> {
    let page_count: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    if page_count == 0 {
        connection.pragma_update(
            None,
            "page_size",
            i64::try_from(OUTBOX_PAGE_SIZE).expect("page size fits SQLite integer"),
        )?;
    }
    let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    if page_size != i64::try_from(OUTBOX_PAGE_SIZE).expect("page size fits SQLite integer") {
        return Err(StorageError::OutboxInvalidOperation);
    }
    let journal_mode: String =
        connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("delete") {
        connection.pragma_update(None, "journal_mode", "DELETE")?;
    }
    let journal_mode: String =
        connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("delete") {
        return Err(StorageError::OutboxInvalidOperation);
    }
    connection.pragma_update(None, "synchronous", "FULL")?;
    let synchronous: i64 = connection.pragma_query_value(None, "synchronous", |row| row.get(0))?;
    if synchronous != 2 {
        return Err(StorageError::OutboxInvalidOperation);
    }
    connection.pragma_update(None, "max_page_count", OUTBOX_MAX_PAGE_COUNT)?;
    connection.pragma_update(None, "locking_mode", "EXCLUSIVE")?;
    let locking_mode: String =
        connection.pragma_query_value(None, "locking_mode", |row| row.get(0))?;
    if !locking_mode.eq_ignore_ascii_case("exclusive") {
        return Err(StorageError::OutboxBusy);
    }
    connection
        .execute_batch("BEGIN EXCLUSIVE; SELECT 1; COMMIT;")
        .map_err(map_open_error)
}

fn initialize_schema(connection: &Connection, path: &Path) -> Result<(), StorageError> {
    let has_schema: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'outbox_schema_version')",
        [],
        |row| row.get(0),
    )?;
    if !has_schema {
        let table_count: i64 = connection.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |row| row.get(0),
        )?;
        if table_count != 0 {
            return Err(StorageError::OutboxInvalidOperation);
        }
        let transaction =
            rusqlite::Transaction::new_unchecked(connection, TransactionBehavior::Exclusive)?;
        transaction.execute_batch(OUTBOX_SCHEMA)?;
        transaction.execute(
            "INSERT INTO outbox_schema_version (version, applied_at_ms) VALUES (?1, 0)",
            [OUTBOX_SCHEMA_VERSION],
        )?;
        check_transaction_budget(&transaction, path)?;
        transaction.commit()?;
    }
    Ok(())
}

fn verify_schema(connection: &Connection) -> Result<(), StorageError> {
    let version: i64 = connection.query_row(
        "SELECT MAX(version) FROM outbox_schema_version",
        [],
        |row| row.get(0),
    )?;
    if version != OUTBOX_SCHEMA_VERSION {
        return Err(StorageError::UnsupportedSchemaVersion { version });
    }
    let max_page_count: i64 =
        connection.pragma_query_value(None, "max_page_count", |row| row.get(0))?;
    if max_page_count != OUTBOX_MAX_PAGE_COUNT {
        return Err(StorageError::OutboxDiskBudgetExceeded);
    }
    Ok(())
}

pub(super) fn check_disk_budget(connection: &Connection, path: &Path) -> Result<(), StorageError> {
    let page_count: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    check_page_budget(path, page_count, page_size, current_journal_size(path)?)
}

fn preflight_disk_budget(path: &Path) -> Result<(), StorageError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(map_open_error)?;
    connection.busy_timeout(Duration::ZERO)?;
    let journal_mode: String =
        connection.pragma_query_value(None, "journal_mode", |row| row.get(0))?;
    let page_count: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    if !journal_mode.eq_ignore_ascii_case("delete")
        || (page_count > 0
            && page_size != i64::try_from(OUTBOX_PAGE_SIZE).expect("page size fits SQLite integer"))
    {
        return Err(StorageError::OutboxInvalidOperation);
    }
    check_page_budget(path, page_count, page_size, current_journal_size(path)?)
}

pub(super) fn check_transaction_budget(
    transaction: &rusqlite::Transaction<'_>,
    path: &Path,
) -> Result<(), StorageError> {
    let page_count: i64 = transaction.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = transaction.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    let journal_bytes = current_journal_size(path)?;
    check_page_budget(path, page_count, page_size, journal_bytes)
}

fn current_journal_size(path: &Path) -> Result<u64, StorageError> {
    path::validate_journal(path)?;
    let journal_path = path::journal_path(path)?;
    match fs::metadata(journal_path) {
        Ok(metadata) => Ok(metadata.len()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(0),
        Err(_) => Err(StorageError::OutboxUnsafePath),
    }
}

fn check_page_budget(
    path: &Path,
    page_count: i64,
    page_size: i64,
    journal_bytes: u64,
) -> Result<(), StorageError> {
    if !(0..=OUTBOX_MAX_PAGE_COUNT).contains(&page_count) || page_size <= 0 {
        return Err(StorageError::OutboxDiskBudgetExceeded);
    }
    let page_bytes = u64::try_from(page_count)
        .ok()
        .and_then(|count| count.checked_mul(u64::try_from(page_size).ok()?))
        .ok_or(StorageError::OutboxDiskBudgetExceeded)?;
    let main_bytes = fs::metadata(path)
        .map_err(StorageError::from)?
        .len()
        .max(page_bytes);
    let worst_case_journal = JOURNAL_HEADER_BUDGET
        .checked_add(
            u64::try_from(page_count)
                .ok()
                .and_then(|count| {
                    count.checked_mul(u64::try_from(page_size).ok()? + SQLITE_PAGE_RECORD_BYTES)
                })
                .ok_or(StorageError::OutboxDiskBudgetExceeded)?,
        )
        .ok_or(StorageError::OutboxDiskBudgetExceeded)?;
    if main_bytes > MAX_OUTBOX_DATABASE_BYTES
        || main_bytes
            .checked_add(worst_case_journal.max(journal_bytes))
            .is_none_or(|total| total > MAX_OUTBOX_TOTAL_BYTES)
    {
        return Err(StorageError::OutboxDiskBudgetExceeded);
    }
    Ok(())
}

fn map_open_error(error: rusqlite::Error) -> StorageError {
    match error {
        rusqlite::Error::SqliteFailure(failure, _)
            if matches!(
                failure.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            StorageError::OutboxBusy
        }
        other => StorageError::Sqlite(other),
    }
}

fn map_open_storage_error(error: StorageError) -> StorageError {
    match error {
        StorageError::Sqlite(rusqlite::Error::SqliteFailure(failure, _))
            if matches!(
                failure.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            StorageError::OutboxBusy
        }
        other => other,
    }
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    use std::fs::{self, OpenOptions};
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    #[test]
    fn main_and_rollback_journal_share_an_eight_mib_budget() {
        let path = budget_file(1024 * 1024);
        let journal_path = path.with_file_name(format!(
            "{}-journal",
            path.file_name()
                .expect("budget database filename")
                .to_string_lossy()
        ));
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&journal_path)
            .expect("create synthetic rollback journal")
            .set_len(7 * 1024 * 1024)
            .expect("set rollback journal size");
        let main_bytes = 1024 * 1024;
        let journal_bytes = fs::metadata(&journal_path)
            .expect("read synthetic rollback journal")
            .len();
        assert!(check_page_budget(&path, 1, 4096, journal_bytes).is_ok());
        OpenOptions::new()
            .write(true)
            .open(&journal_path)
            .expect("reopen synthetic rollback journal")
            .set_len(journal_bytes + 1)
            .expect("exceed combined file budget by one byte");
        assert!(matches!(
            check_page_budget(
                &path,
                1,
                4096,
                fs::metadata(&journal_path)
                    .expect("read oversized rollback journal")
                    .len()
            ),
            Err(StorageError::OutboxDiskBudgetExceeded)
        ));
        assert!(matches!(
            check_page_budget(&path, 1, 4096, MAX_OUTBOX_TOTAL_BYTES),
            Err(StorageError::OutboxDiskBudgetExceeded)
        ));
        assert_eq!(
            fs::metadata(&path).expect("read budget file").len(),
            main_bytes
        );
        let _ = fs::remove_file(path);
        let _ = fs::remove_file(journal_path);
    }

    #[test]
    fn page_count_and_main_file_limit_are_checked_separately() {
        let path = budget_file(MAX_OUTBOX_DATABASE_BYTES + 1);
        assert!(matches!(
            check_page_budget(&path, 1, 4096, 0),
            Err(StorageError::OutboxDiskBudgetExceeded)
        ));
        assert!(matches!(
            check_page_budget(&path, OUTBOX_MAX_PAGE_COUNT + 1, 4096, 0),
            Err(StorageError::OutboxDiskBudgetExceeded)
        ));
        let _ = fs::remove_file(path);
    }

    fn budget_file(length: u64) -> std::path::PathBuf {
        let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "siftivra-outbox-budget-{}-{id}.sqlite",
            std::process::id()
        ));
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("create isolated budget file")
            .set_len(length)
            .expect("set isolated budget size");
        path
    }
}
