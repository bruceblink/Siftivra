use super::test_support::{TempDatabase, encryption_key, scope};
use super::*;
use std::fs;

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
fn encrypted_rekey_error_mapping_preserves_actionable_sqlite_failures() {
    let disk_full = StorageError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
        None,
    ));
    assert!(matches!(
        map_encrypted_rekey_error(disk_full),
        StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _))
            if error.code == rusqlite::ErrorCode::DiskFull
    ));

    let locked = StorageError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
        None,
    ));
    assert!(matches!(
        map_encrypted_rekey_error(locked),
        StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _))
            if error.code == rusqlite::ErrorCode::DatabaseBusy
    ));

    for code in [rusqlite::ffi::SQLITE_CORRUPT, rusqlite::ffi::SQLITE_NOTADB] {
        let rejected = StorageError::Sqlite(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(code),
            None,
        ));
        assert!(matches!(
            map_encrypted_rekey_error(rejected),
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
