use super::*;
use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::ErrorCode;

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

fn encryption_key(byte: u8) -> StorageKey {
    StorageKey::from_bytes(&[byte; STORAGE_KEY_BYTES]).expect("valid encryption key")
}

#[test]
fn encrypted_storage_reopens_without_plaintext_header_and_rejects_wrong_key() {
    let database = TempDatabase::new();
    let key = encryption_key(0x11);
    let encrypted_scope = scope("encrypted-node", "encrypted-feed");
    {
        let mut storage = Storage::open_encrypted(&database.path, &key).unwrap();
        storage
            .put_cache_snapshot(&encrypted_scope, 10, b"encrypted-payload", true)
            .unwrap();
        assert_eq!(storage.schema_version().unwrap(), SCHEMA_VERSION);
    }

    let bytes = fs::read(&database.path).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3\0"));

    let reopened = Storage::open_encrypted(&database.path, &key).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&encrypted_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"encrypted-payload"
    );

    let before_wrong_key = fs::read(&database.path).unwrap();
    let wrong_key = encryption_key(0x22);
    assert!(matches!(
        Storage::open_encrypted(&database.path, &wrong_key),
        Err(StorageError::EncryptedDatabaseRejected)
    ));
    assert_eq!(fs::read(&database.path).unwrap(), before_wrong_key);
}

#[test]
fn encrypted_storage_uses_rollback_journal_for_disk_full_recovery() {
    let database = TempDatabase::new();
    let key = encryption_key(0x12);
    let storage = Storage::open_encrypted(&database.path, &key).unwrap();

    assert_eq!(
        storage.journal_mode().unwrap().to_ascii_lowercase(),
        "delete"
    );
}

#[test]
fn encrypted_open_error_mapping_preserves_actionable_sqlite_failures() {
    let disk_full = StorageError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
        None,
    ));
    assert!(matches!(
        map_encrypted_open_error(disk_full),
        StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _))
            if error.code == ErrorCode::DiskFull
    ));

    let cannot_open = StorageError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
        None,
    ));
    assert!(matches!(
        map_encrypted_open_error(cannot_open),
        StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _))
            if error.code == ErrorCode::CannotOpen
    ));

    for code in [rusqlite::ffi::SQLITE_CORRUPT, rusqlite::ffi::SQLITE_NOTADB] {
        let rejected = StorageError::Sqlite(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(code),
            None,
        ));
        assert!(matches!(
            map_encrypted_open_error(rejected),
            StorageError::EncryptedDatabaseRejected
        ));
    }
}

#[test]
fn encrypted_storage_rejects_key_lengths_without_exposing_key_bytes() {
    let error = StorageKey::from_bytes(&[0xabu8; STORAGE_KEY_BYTES - 1]).unwrap_err();
    match error {
        StorageError::InvalidEncryptionKeyLength { expected, actual } => {
            assert_eq!(expected, STORAGE_KEY_BYTES);
            assert_eq!(actual, STORAGE_KEY_BYTES - 1);
        }
        other => panic!("unexpected error: {other:?}"),
    }
    let key = encryption_key(0x33);
    assert_eq!(format!("{key:?}"), "StorageKey(REDACTED)");
}

#[test]
fn encrypted_in_memory_storage_round_trips_data() {
    let key = encryption_key(0x44);
    let encrypted_scope = scope("memory-node", "memory-feed");
    let mut storage = Storage::open_in_memory_encrypted(&key).unwrap();
    storage
        .put_cache_snapshot(&encrypted_scope, 20, b"memory-payload", true)
        .unwrap();
    assert_eq!(
        storage
            .get_cache_snapshot(&encrypted_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"memory-payload"
    );
}

#[test]
fn encrypted_storage_rotates_key_and_preserves_data() {
    let database = TempDatabase::new();
    let old_key = encryption_key(0x91);
    let new_key = encryption_key(0x92);
    let encrypted_scope = scope("rotation-node", "rotation-feed");
    {
        let mut storage = Storage::open_encrypted(&database.path, &old_key).unwrap();
        storage
            .put_cache_snapshot(&encrypted_scope, 30, b"rotation-payload", true)
            .unwrap();
        storage.rotate_encryption_key(&new_key).unwrap();
    }

    let bytes = fs::read(&database.path).unwrap();
    assert!(!bytes.starts_with(b"SQLite format 3\0"));
    let reopened = Storage::open_encrypted(&database.path, &new_key).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&encrypted_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"rotation-payload"
    );
    assert!(matches!(
        Storage::open_encrypted(&database.path, &old_key),
        Err(StorageError::EncryptedDatabaseRejected)
    ));
}

#[test]
fn plaintext_storage_migrates_to_encrypted_database() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let data_scope = scope("migration-node", "migration-feed");
    let exported = {
        let mut storage = Storage::open(&source.path).unwrap();
        storage
            .put_cache_snapshot(&data_scope, 10, b"migration-payload", true)
            .unwrap();
        storage
            .set_reading_state(&data_scope, "migration-article", ReadingStatus::Saved, 20)
            .unwrap();
        storage.export_snapshot().unwrap()
    };
    let source_before = fs::read(&source.path).unwrap();
    let key = encryption_key(0x55);

    Storage::migrate_plaintext_to_encrypted(&source.path, &destination.path, &key).unwrap();

    assert_eq!(fs::read(&source.path).unwrap(), source_before);
    let encrypted = Storage::open_encrypted(&destination.path, &key).unwrap();
    assert_eq!(encrypted.export_snapshot().unwrap(), exported);
    assert!(
        !fs::read(&destination.path)
            .unwrap()
            .starts_with(b"SQLite format 3\0")
    );
}

#[test]
fn plaintext_migration_rejects_wrong_key_after_successful_reopen() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let key = encryption_key(0x66);
    Storage::open(&source.path).unwrap();
    Storage::migrate_plaintext_to_encrypted(&source.path, &destination.path, &key).unwrap();

    assert!(matches!(
        Storage::open_encrypted(&destination.path, &encryption_key(0x77)),
        Err(StorageError::EncryptedDatabaseRejected)
    ));
}

#[test]
fn plaintext_migration_rejects_existing_destination_without_mutation() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    let source_before = fs::read(&source.path).unwrap();
    let destination_before = fs::read(&destination.path).unwrap();

    assert!(matches!(
        Storage::migrate_plaintext_to_encrypted(
            &source.path,
            &destination.path,
            &encryption_key(0x88),
        ),
        Err(StorageError::DestinationExists)
    ));
    assert_eq!(fs::read(&source.path).unwrap(), source_before);
    assert_eq!(fs::read(&destination.path).unwrap(), destination_before);
}

#[test]
fn encrypted_export_writes_sqlcipher_database_and_cleans_temporary_file() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let data_scope = scope("export-node", "export-feed");
    let key = encryption_key(0x99);
    let expected = {
        let mut storage = Storage::open(&source.path).unwrap();
        storage
            .put_cache_snapshot(&data_scope, 30, b"encrypted-export", true)
            .unwrap();
        storage.export_snapshot().unwrap()
    };
    let storage = Storage::open(&source.path).unwrap();
    let parent = destination.path.parent().unwrap();
    let temporary_before = migration_temp_paths(parent);

    storage
        .export_encrypted_to(&destination.path, &key)
        .unwrap();

    assert!(
        !fs::read(&destination.path)
            .unwrap()
            .starts_with(b"SQLite format 3\0")
    );
    let reopened = Storage::open_encrypted(&destination.path, &key).unwrap();
    assert_eq!(reopened.export_snapshot().unwrap(), expected);
    assert_eq!(migration_temp_paths(parent), temporary_before);
    assert!(matches!(
        Storage::open_encrypted(&destination.path, &encryption_key(0x9a)),
        Err(StorageError::EncryptedDatabaseRejected)
    ));
}

#[test]
fn encrypted_export_rejects_existing_destination_without_mutation() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    let source_storage = Storage::open(&source.path).unwrap();
    let destination_before = fs::read(&destination.path).unwrap();

    assert!(matches!(
        source_storage.export_encrypted_to(&destination.path, &encryption_key(0x9b)),
        Err(StorageError::DestinationExists)
    ));
    assert_eq!(fs::read(&destination.path).unwrap(), destination_before);
}

#[test]
fn encrypted_restore_reopens_and_preserves_source_bytes() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let data_scope = scope("restore-node", "restore-feed");
    let key = encryption_key(0x9c);
    let expected = {
        let mut storage = Storage::open_encrypted(&source.path, &key).unwrap();
        storage
            .put_cache_snapshot(&data_scope, 40, b"restore-cache", true)
            .unwrap();
        storage
            .set_reading_state(&data_scope, "restore-article", ReadingStatus::Saved, 50)
            .unwrap();
        storage.export_snapshot().unwrap()
    };
    let source_before = fs::read(&source.path).unwrap();
    let parent = destination.path.parent().unwrap();
    let temporary_before = migration_temp_paths(parent);

    Storage::restore_encrypted_from(&source.path, &destination.path, &key).unwrap();

    assert_eq!(fs::read(&source.path).unwrap(), source_before);
    assert_eq!(
        Storage::open_encrypted(&destination.path, &key)
            .unwrap()
            .export_snapshot()
            .unwrap(),
        expected
    );
    assert!(
        !fs::read(&destination.path)
            .unwrap()
            .starts_with(b"SQLite format 3\0")
    );
    assert_eq!(migration_temp_paths(parent), temporary_before);
}

#[test]
fn encrypted_restore_rejects_wrong_key_without_mutation_or_temp_files() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let key = encryption_key(0x9d);
    Storage::open_encrypted(&source.path, &key).unwrap();
    let source_before = fs::read(&source.path).unwrap();
    let parent = destination.path.parent().unwrap();
    let temporary_before = migration_temp_paths(parent);

    assert!(matches!(
        Storage::restore_encrypted_from(&source.path, &destination.path, &encryption_key(0x9e)),
        Err(StorageError::EncryptedDatabaseRejected)
    ));
    assert_eq!(fs::read(&source.path).unwrap(), source_before);
    assert!(!destination.path.exists());
    assert_eq!(migration_temp_paths(parent), temporary_before);
}

#[test]
fn encrypted_restore_rejects_existing_destination_without_mutation() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    let key = encryption_key(0x9f);
    Storage::open_encrypted(&source.path, &key).unwrap();
    let source_before = fs::read(&source.path).unwrap();
    let destination_before = fs::read(&destination.path).unwrap();

    assert!(matches!(
        Storage::restore_encrypted_from(&source.path, &destination.path, &key),
        Err(StorageError::DestinationExists)
    ));
    assert_eq!(fs::read(&source.path).unwrap(), source_before);
    assert_eq!(fs::read(&destination.path).unwrap(), destination_before);
}

fn migration_temp_paths(parent: &std::path::Path) -> Vec<PathBuf> {
    fs::read_dir(parent)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(".siftivra-migration-"))
        })
        .collect()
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
fn open_rejects_directory_path_without_mutating_it() {
    let database = TempDatabase::new();
    fs::remove_file(&database.path).unwrap();
    fs::create_dir(&database.path).unwrap();

    let result = Storage::open(&database.path);

    assert!(matches!(result, Err(StorageError::Sqlite(_))));
    assert!(database.path.is_dir());
    fs::remove_dir(&database.path).unwrap();
}

#[test]
fn open_rejects_corrupt_database_without_replacing_bytes() {
    let database = TempDatabase::new();
    let corrupt = b"not a sqlite database";
    fs::write(&database.path, corrupt).unwrap();

    let result = Storage::open(&database.path);

    assert!(matches!(result, Err(StorageError::Sqlite(_))));
    assert_eq!(fs::read(&database.path).unwrap(), corrupt);
}

#[test]
fn open_rejects_unsupported_schema_without_mutating_database() {
    let database = TempDatabase::new();
    {
        let connection = rusqlite::Connection::open(&database.path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE schema_version (version INTEGER PRIMARY KEY, applied_at_ms INTEGER NOT NULL); \
                 INSERT INTO schema_version (version, applied_at_ms) VALUES (3, 0);",
            )
            .unwrap();
    }
    let before = fs::read(&database.path).unwrap();
    let result = Storage::open(&database.path);
    assert!(matches!(
        result,
        Err(StorageError::UnsupportedSchemaVersion { version: 3 })
    ));
    assert_eq!(fs::read(&database.path).unwrap(), before);
}

#[test]
fn interrupted_write_transaction_rolls_back_and_reopens_cleanly() {
    let database = TempDatabase::new();
    let cache_scope = scope("node", "feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&cache_scope, 10, b"baseline", true)
        .unwrap();
    storage
        .set_reading_state(&cache_scope, "article-before", ReadingStatus::Read, 10)
        .unwrap();

    // Interrupt a large insert through SQLite's deterministic progress hook.
    // The production write helper must drop the transaction and roll it back.
    const INTERRUPT_AFTER_OPS: usize = 1_000;
    let progress_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let handler_calls = Arc::clone(&progress_calls);
    storage
        .connection
        .progress_handler(
            1,
            Some(move || handler_calls.fetch_add(1, Ordering::Relaxed) >= INTERRUPT_AFTER_OPS),
        )
        .unwrap();
    let interrupted = storage.write_transaction(|transaction| {
        transaction.execute(
            r#"
                WITH RECURSIVE numbers(value) AS (
                    SELECT 1
                    UNION ALL
                    SELECT value + 1 FROM numbers WHERE value < 1000
                )
                INSERT INTO cache_snapshot (
                    node_scope, api_scope, account_scope, query_fingerprint,
                    fetched_at_ms, payload, complete
                )
                SELECT
                    'node', 'v1', 'account',
                    printf('interrupted-%d-%d', first.value, second.value),
                    20, randomblob(8), 1
                FROM numbers AS first CROSS JOIN numbers AS second
            "#,
            [],
        )?;
        Ok(())
    });
    storage
        .connection
        .progress_handler(0, None::<fn() -> bool>)
        .unwrap();

    assert!(progress_calls.load(Ordering::Relaxed) >= INTERRUPT_AFTER_OPS);
    assert!(matches!(
        interrupted,
        Err(StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _)))
            if error.code == ErrorCode::OperationInterrupted
    ));
    assert_eq!(
        storage
            .get_cache_snapshot(&cache_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"baseline"
    );
    assert_eq!(
        storage
            .get_reading_state(&cache_scope, "article-before")
            .unwrap(),
        ReadingStatus::Read
    );
    drop(storage);

    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&cache_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"baseline"
    );
    assert_eq!(
        reopened
            .get_reading_state(&cache_scope, "article-before")
            .unwrap(),
        ReadingStatus::Read
    );
    let interrupted_count: i64 = reopened
        .connection
        .query_row(
            "SELECT COUNT(*) FROM cache_snapshot WHERE query_fingerprint LIKE 'interrupted-%'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(interrupted_count, 0);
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
fn independent_connections_share_committed_cache_without_clearing_reading_state() {
    let database = TempDatabase::new();
    let first_scope = scope("node-a", "feed");
    let second_scope = scope("node-b", "feed");
    let mut writer = Storage::open(&database.path).unwrap();
    let mut peer = Storage::open(&database.path).unwrap();

    writer
        .put_cache_snapshot(&first_scope, 10, b"complete", true)
        .unwrap();
    writer
        .set_reading_state(&first_scope, "article-1", ReadingStatus::Read, 10)
        .unwrap();
    assert_eq!(
        peer.get_cache_snapshot(&first_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"complete"
    );
    assert_eq!(
        peer.get_reading_state(&first_scope, "article-1").unwrap(),
        ReadingStatus::Read
    );

    assert_eq!(
        peer.put_cache_snapshot(&first_scope, 20, b"partial", false)
            .unwrap(),
        CacheWriteOutcome::RetainedComplete
    );
    assert_eq!(
        writer
            .get_cache_snapshot(&first_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"complete"
    );
    peer.put_cache_snapshot(&second_scope, 30, b"other", true)
        .unwrap();
    assert!(writer.get_cache_snapshot(&second_scope).unwrap().is_some());

    assert!(peer.remove_cache_snapshot(&first_scope).unwrap());
    assert!(writer.get_cache_snapshot(&first_scope).unwrap().is_none());
    assert_eq!(
        writer.get_reading_state(&first_scope, "article-1").unwrap(),
        ReadingStatus::Read
    );
    assert!(peer.get_cache_snapshot(&second_scope).unwrap().is_some());
}

#[test]
fn independent_process_commits_are_visible_without_clearing_reading_state() {
    let database = TempDatabase::new();
    let process_scope = scope("node-process", "feed");
    let other_scope = scope("node-other", "feed");
    let mut parent = Storage::open(&database.path).unwrap();
    parent
        .put_cache_snapshot(&other_scope, 5, b"other", true)
        .unwrap();

    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests::committed_probe_child", "--nocapture"])
        .env("SIFTIVRA_STORAGE_COMMITTED_PROBE", &database.path)
        .status()
        .expect("start committed storage probe child");
    assert!(status.success(), "committed storage probe must succeed");

    assert_eq!(
        parent
            .get_cache_snapshot(&process_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"child"
    );
    assert_eq!(
        parent
            .get_reading_state(&process_scope, "article-child")
            .unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(
        parent
            .get_cache_snapshot(&other_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"other"
    );

    assert!(parent.remove_cache_snapshot(&process_scope).unwrap());
    assert!(parent.get_cache_snapshot(&process_scope).unwrap().is_none());
    assert_eq!(
        parent
            .get_reading_state(&process_scope, "article-child")
            .unwrap(),
        ReadingStatus::Saved
    );
    assert!(parent.get_cache_snapshot(&other_scope).unwrap().is_some());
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
fn sqlite_full_write_failure_preserves_previous_data_after_reopen() {
    let database = TempDatabase::new();
    let existing_scope = scope("node", "existing");
    let failed_scope = scope("node", "failed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&existing_scope, 10, b"before", true)
        .unwrap();
    storage
        .set_reading_state(&existing_scope, "article-before", ReadingStatus::Read, 10)
        .unwrap();
    let page_count: i64 = storage
        .connection
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .unwrap();
    storage
        .connection
        .pragma_update(None, "max_page_count", page_count)
        .unwrap();

    let result = storage.put_cache_snapshot(&failed_scope, 20, &[b'x'; 16 * 1024], true);
    assert!(matches!(
        result,
        Err(StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _)))
            if error.code == ErrorCode::DiskFull
    ));
    assert_eq!(
        storage
            .get_cache_snapshot(&existing_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"before"
    );
    assert_eq!(
        storage
            .get_reading_state(&existing_scope, "article-before")
            .unwrap(),
        ReadingStatus::Read
    );
    drop(storage);

    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&existing_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"before"
    );
    assert_eq!(
        reopened
            .get_reading_state(&existing_scope, "article-before")
            .unwrap(),
        ReadingStatus::Read
    );
    assert!(
        reopened
            .get_cache_snapshot(&failed_scope)
            .unwrap()
            .is_none()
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

#[test]
fn abrupt_process_exit_does_not_publish_partial_transaction() {
    let database = TempDatabase::new();
    let scope = scope("node", "feed");
    {
        let mut storage = Storage::open(&database.path).unwrap();
        storage
            .put_cache_snapshot(&scope, 10, b"before", true)
            .unwrap();
        storage
            .set_reading_state(&scope, "article-before", ReadingStatus::Read, 10)
            .unwrap();
    }

    let status = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "tests::crash_probe_child", "--nocapture"])
        .env("SIFTIVRA_STORAGE_CRASH_PROBE", &database.path)
        .status()
        .expect("start crash probe child");
    assert!(!status.success(), "crash probe must terminate abnormally");

    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&scope)
            .unwrap()
            .unwrap()
            .payload,
        b"before"
    );
    assert_eq!(
        reopened
            .get_reading_state(&scope, "article-before")
            .unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        reopened.get_reading_state(&scope, "article-after").unwrap(),
        ReadingStatus::Unread
    );
}

#[test]
fn crash_probe_child() {
    let Some(path) = std::env::var_os("SIFTIVRA_STORAGE_CRASH_PROBE") else {
        return;
    };
    let mut storage = Storage::open(path).unwrap();
    let result: Result<(), StorageError> = storage.write_transaction(|transaction| {
            transaction.execute(
                "INSERT OR REPLACE INTO cache_snapshot (node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete) VALUES ('node', 'v1', 'account', 'feed', 20, 'after', 1)",
                [],
            )?;
            transaction.execute(
                "UPDATE reading_state SET status = 'hidden', updated_at_ms = 20 WHERE node_scope = 'node' AND account_scope = 'account' AND profile = 'profile' AND article_key = 'article-before'",
                [],
            )?;
            transaction.execute(
                "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES ('node', 'account', 'profile', 'article-after', 'saved', 20)",
                [],
            )?;
            std::process::exit(101);
        });
    let _ = result;
}

#[test]
fn committed_probe_child() {
    let Some(path) = std::env::var_os("SIFTIVRA_STORAGE_COMMITTED_PROBE") else {
        return;
    };
    let process_scope = scope("node-process", "feed");
    let mut storage = Storage::open(path).unwrap();
    storage
        .put_cache_snapshot(&process_scope, 20, b"child", true)
        .unwrap();
    storage
        .set_reading_state(&process_scope, "article-child", ReadingStatus::Saved, 20)
        .unwrap();
}
