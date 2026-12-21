use super::test_support::{TempDatabase, encryption_key, scope};
use super::*;
use std::fs;
use std::path::PathBuf;

use rusqlite::ErrorCode;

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

#[test]
fn encrypted_restore_rejects_non_quiescent_source_without_destination() {
    let source = TempDatabase::new();
    let destination = TempDatabase::new();
    fs::remove_file(&destination.path).unwrap();
    let key = encryption_key(0xa0);
    Storage::open_encrypted(&source.path, &key).unwrap();
    let source_before = fs::read(&source.path).unwrap();
    let sidecar = sqlite_sidecar_path(&source.path, "-wal");
    fs::write(&sidecar, b"active journal").unwrap();

    assert!(matches!(
        Storage::restore_encrypted_from(&source.path, &destination.path, &key),
        Err(StorageError::RestoreSourceNotQuiescent)
    ));
    assert_eq!(fs::read(&source.path).unwrap(), source_before);
    assert!(!destination.path.exists());
    fs::remove_file(sidecar).unwrap();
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
