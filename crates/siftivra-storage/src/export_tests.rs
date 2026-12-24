use super::super::ReadingStatus;
use super::*;
use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[path = "export_consistency_tests.rs"]
mod consistency;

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
                "siftivra-export-{process}-{timestamp}-{sequence}.sqlite"
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    drop(file);
                    return Self { path };
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary export database: {error}"),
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

fn scope(query: &str) -> StorageScope {
    StorageScope::new("node", "v1", "account", "profile", query).unwrap()
}

fn history_scope(query: &str) -> HistorySearchScope {
    HistorySearchScope::new(
        HistorySearchScopeInput::new("node", "v1", "account", "profile", query.to_owned(), 30)
            .with_source_key("hackernews")
            .with_since_key("1700000000000"),
    )
    .unwrap()
}

#[test]
fn export_import_round_trip_is_stable_across_reopen() {
    let database = TempDatabase::new();
    let first = scope("feed-a");
    let second = scope("feed-b");
    let history = history_scope("rust");
    let exported = {
        let mut storage = Storage::open(&database.path).unwrap();
        storage
            .put_cache_snapshot(&first, 10, b"cache-a", true)
            .unwrap();
        storage
            .set_reading_state(&second, "article-b", ReadingStatus::Saved, 20)
            .unwrap();
        storage
            .put_history_search_snapshot(&history, 30, br#"{"items":[]}"#, true)
            .unwrap();
        storage.export_snapshot().unwrap()
    };
    let reopened = TempDatabase::new();
    {
        let mut target = Storage::open(&reopened.path).unwrap();
        target.import_snapshot(&exported).unwrap();
        assert_eq!(
            target.get_cache_snapshot(&first).unwrap().unwrap().payload,
            b"cache-a"
        );
        assert_eq!(
            target.get_reading_state(&second, "article-b").unwrap(),
            ReadingStatus::Saved
        );
        assert_eq!(
            target
                .get_history_search_snapshot(&history)
                .unwrap()
                .unwrap()
                .payload,
            br#"{"items":[]}"#
        );
        assert_eq!(target.export_snapshot().unwrap(), exported);
    }
    let reopened_target = Storage::open(&reopened.path).unwrap();
    assert_eq!(
        reopened_target
            .get_cache_snapshot(&first)
            .unwrap()
            .unwrap()
            .payload,
        b"cache-a"
    );
    assert_eq!(
        reopened_target
            .get_reading_state(&second, "article-b")
            .unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(
        reopened_target
            .get_history_search_snapshot(&history)
            .unwrap()
            .unwrap()
            .payload,
        br#"{"items":[]}"#
    );
    assert_eq!(reopened_target.export_snapshot().unwrap(), exported);
}

#[test]
fn import_replacement_is_stable_after_reopen() {
    let source_database = TempDatabase::new();
    let target_database = TempDatabase::new();
    let imported_scope = scope("imported");
    let old_scope = scope("old");
    let imported_history = history_scope("imported-history");
    let old_history = history_scope("old-history");
    let exported = {
        let mut source = Storage::open(&source_database.path).unwrap();
        source
            .put_cache_snapshot(&imported_scope, 20, b"imported-cache", true)
            .unwrap();
        source
            .set_reading_state(
                &imported_scope,
                "article-imported",
                ReadingStatus::Saved,
                20,
            )
            .unwrap();
        source
            .put_history_search_snapshot(&imported_history, 20, br#"{"items":[1]}"#, true)
            .unwrap();
        source.export_snapshot().unwrap()
    };

    {
        let mut target = Storage::open(&target_database.path).unwrap();
        target
            .put_cache_snapshot(&old_scope, 10, b"old-cache", true)
            .unwrap();
        target
            .set_reading_state(&old_scope, "article-old", ReadingStatus::Read, 10)
            .unwrap();
        target
            .put_history_search_snapshot(&old_history, 10, br#"{"items":[0]}"#, true)
            .unwrap();
        target.import_snapshot(&exported).unwrap();

        assert!(target.get_cache_snapshot(&old_scope).unwrap().is_none());
        assert_eq!(
            target
                .get_cache_snapshot(&imported_scope)
                .unwrap()
                .unwrap()
                .payload,
            b"imported-cache"
        );
        assert_eq!(
            target.get_reading_state(&old_scope, "article-old").unwrap(),
            ReadingStatus::Unread
        );
        assert!(
            target
                .get_history_search_snapshot(&old_history)
                .unwrap()
                .is_none()
        );
        assert_eq!(
            target
                .get_history_search_snapshot(&imported_history)
                .unwrap()
                .unwrap()
                .payload,
            br#"{"items":[1]}"#
        );
        assert_eq!(target.export_snapshot().unwrap(), exported);
    }

    let reopened = Storage::open(&target_database.path).unwrap();
    assert!(reopened.get_cache_snapshot(&old_scope).unwrap().is_none());
    assert_eq!(
        reopened
            .get_reading_state(&imported_scope, "article-imported")
            .unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(
        reopened
            .get_history_search_snapshot(&imported_history)
            .unwrap()
            .unwrap()
            .payload,
        br#"{"items":[1]}"#
    );
    assert_eq!(reopened.export_snapshot().unwrap(), exported);
}

#[test]
fn legacy_v1_export_imports_without_archive_rows_and_outputs_v2() {
    let database = TempDatabase::new();
    let old_history = history_scope("old-history");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_history_search_snapshot(&old_history, 10, br#"{"old":true}"#, true)
        .unwrap();

    let legacy = br#"{"version":1,"cache_snapshots":[],"reading_states":[]}"#;
    storage.import_snapshot(legacy).unwrap();
    assert!(
        storage
            .get_history_search_snapshot(&old_history)
            .unwrap()
            .is_none()
    );
    let exported: serde_json::Value =
        serde_json::from_slice(&storage.export_snapshot().unwrap()).unwrap();
    assert_eq!(exported["version"], 2);
    assert_eq!(exported["history_search_snapshots"], serde_json::json!([]));
}

#[test]
fn legacy_v1_rejects_history_field_without_mutation() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old", true)
        .unwrap();
    let legacy_with_history =
        br#"{"version":1,"cache_snapshots":[],"reading_states":[],"history_search_snapshots":[]}"#;

    assert!(matches!(
        storage.import_snapshot(legacy_with_history),
        Err(StorageError::ExportInvalid)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );

    let legacy_with_null =
        br#"{"version":1,"cache_snapshots":[],"reading_states":[],"history_search_snapshots":null}"#;
    assert!(matches!(
        storage.import_snapshot(legacy_with_null),
        Err(StorageError::ExportDecode)
    ));
}

#[test]
fn invalid_import_preserves_existing_data() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old", true)
        .unwrap();
    let invalid = br#"{"version":99,"cache_snapshots":[],"reading_states":[]}"#;
    assert!(matches!(
        storage.import_snapshot(invalid),
        Err(StorageError::ExportUnsupportedVersion { version: 99 })
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );
}

#[test]
fn export_rejects_an_invalid_persisted_row_before_serializing() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .set_reading_state(&scope, "article", ReadingStatus::Read, 1)
        .unwrap();
    storage
        .connection
        .pragma_update(None, "ignore_check_constraints", true)
        .unwrap();
    storage
        .connection
        .execute("UPDATE reading_state SET status = 'broken'", [])
        .unwrap();

    assert!(matches!(
        storage.export_snapshot(),
        Err(StorageError::ExportInvalid)
    ));
}

#[test]
fn export_rejects_more_than_the_bounded_record_limit() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
            .write_transaction(|transaction| {
                for index in 0..=MAX_EXPORT_RECORDS {
                    transaction.execute(
                        "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![
                            scope.node_scope,
                            scope.account_scope,
                            scope.profile,
                            format!("article-{index}"),
                            "read",
                            1_i64,
                        ],
                    )?;
                }
                Ok(())
            })
            .unwrap();

    assert!(matches!(
        storage.export_snapshot(),
        Err(StorageError::ExportTooLarge)
    ));
}

#[test]
fn export_rejects_serialized_size_before_record_limit() {
    let database = TempDatabase::new();
    let scope = scope("large-payload");
    let mut storage = Storage::open(&database.path).unwrap();
    let payload = vec![255; MAX_CACHE_PAYLOAD_BYTES];
    storage
        .put_cache_snapshot(&scope, 1, &payload, true)
        .unwrap();

    assert!(matches!(
        storage.export_snapshot(),
        Err(StorageError::ExportTooLarge)
    ));
}

#[test]
fn unknown_fields_are_rejected_without_mutation() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old", true)
        .unwrap();
    let unknown_envelope =
        br#"{"version":1,"cache_snapshots":[],"reading_states":[],"future":true}"#;
    assert!(matches!(
        storage.import_snapshot(unknown_envelope),
        Err(StorageError::ExportDecode)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );

    let unknown_record = br#"{"version":1,"cache_snapshots":[{"node_scope":"node","api_scope":"v1","account_scope":"account","query_fingerprint":"feed","fetched_at_ms":1,"payload":[1],"complete":true,"future":true}],"reading_states":[]}"#;
    assert!(matches!(
        storage.import_snapshot(unknown_record),
        Err(StorageError::ExportDecode)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );
}

#[test]
fn duplicate_records_are_rejected_without_mutation() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old", true)
        .unwrap();
    let duplicate = br#"{"version":1,"cache_snapshots":[{"node_scope":"node","api_scope":"v1","account_scope":"account","query_fingerprint":"feed","fetched_at_ms":1,"payload":[1],"complete":true},{"node_scope":"node","api_scope":"v1","account_scope":"account","query_fingerprint":"feed","fetched_at_ms":2,"payload":[2],"complete":true}],"reading_states":[]}"#;
    assert!(matches!(
        storage.import_snapshot(duplicate),
        Err(StorageError::ExportInvalid)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );
}

#[test]
fn sqlite_failure_during_import_rolls_back_all_tables_after_reopen() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old-cache", true)
        .unwrap();
    storage
        .set_reading_state(&scope, "article-old", ReadingStatus::Read, 10)
        .unwrap();
    storage
            .connection
            .execute_batch(
                "CREATE TRIGGER reject_import_reading BEFORE INSERT ON reading_state BEGIN SELECT RAISE(ABORT, 'test import failure'); END;",
            )
            .unwrap();

    let imported = br#"{
            "version":1,
            "cache_snapshots":[{"node_scope":"node","api_scope":"v1","account_scope":"account","query_fingerprint":"feed","fetched_at_ms":20,"payload":[110,101,119],"complete":true}],
            "reading_states":[{"node_scope":"node","account_scope":"account","profile":"profile","article_key":"article-new","status":"saved","updated_at_ms":20}]
        }"#;
    assert!(matches!(
        storage.import_snapshot(imported),
        Err(StorageError::Sqlite(_))
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old-cache"
    );
    assert_eq!(
        storage.get_reading_state(&scope, "article-old").unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        storage.get_reading_state(&scope, "article-new").unwrap(),
        ReadingStatus::Unread
    );

    storage
        .connection
        .execute_batch("DROP TRIGGER reject_import_reading")
        .unwrap();
    drop(storage);
    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&scope)
            .unwrap()
            .unwrap()
            .payload,
        b"old-cache"
    );
    assert_eq!(
        reopened.get_reading_state(&scope, "article-old").unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        reopened.get_reading_state(&scope, "article-new").unwrap(),
        ReadingStatus::Unread
    );
}

#[test]
fn sqlite_failure_during_history_import_rolls_back_all_tables_after_reopen() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let old_history = history_scope("old-history");
    let imported_history = history_scope("imported-history");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old-cache", true)
        .unwrap();
    storage
        .set_reading_state(&scope, "article-old", ReadingStatus::Read, 10)
        .unwrap();
    storage
        .put_history_search_snapshot(&old_history, 10, br#"{"items":[0]}"#, true)
        .unwrap();
    storage
        .connection
        .execute_batch(
            "CREATE TRIGGER reject_import_history BEFORE INSERT ON history_search_snapshot BEGIN SELECT RAISE(ABORT, 'test history import failure'); END;",
        )
        .unwrap();

    let imported = br#"{
            "version":2,
            "cache_snapshots":[{"node_scope":"node","api_scope":"v1","account_scope":"account","query_fingerprint":"feed","fetched_at_ms":20,"payload":[110,101,119],"complete":true}],
            "reading_states":[{"node_scope":"node","account_scope":"account","profile":"profile","article_key":"article-new","status":"saved","updated_at_ms":20}],
            "history_search_snapshots":[{"node_scope":"node","api_scope":"v1","account_scope":"account","profile":"profile","query":"imported-history","source_key":"hackernews","since_key":"1700000000000","limit":30,"fetched_at_ms":20,"payload":[110,101,119],"complete":true}]
        }"#;
    assert!(matches!(
        storage.import_snapshot(imported),
        Err(StorageError::Sqlite(_))
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old-cache"
    );
    assert_eq!(
        storage.get_reading_state(&scope, "article-old").unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        storage.get_reading_state(&scope, "article-new").unwrap(),
        ReadingStatus::Unread
    );
    assert_eq!(
        storage
            .get_history_search_snapshot(&old_history)
            .unwrap()
            .unwrap()
            .payload,
        br#"{"items":[0]}"#
    );
    assert!(
        storage
            .get_history_search_snapshot(&imported_history)
            .unwrap()
            .is_none()
    );

    storage
        .connection
        .execute_batch("DROP TRIGGER reject_import_history")
        .unwrap();
    drop(storage);
    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&scope)
            .unwrap()
            .unwrap()
            .payload,
        b"old-cache"
    );
    assert_eq!(
        reopened.get_reading_state(&scope, "article-old").unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        reopened.get_reading_state(&scope, "article-new").unwrap(),
        ReadingStatus::Unread
    );
    assert_eq!(
        reopened
            .get_history_search_snapshot(&old_history)
            .unwrap()
            .unwrap()
            .payload,
        br#"{"items":[0]}"#
    );
    assert!(
        reopened
            .get_history_search_snapshot(&imported_history)
            .unwrap()
            .is_none()
    );
}

#[test]
fn invalid_record_and_oversize_imports_are_rejected() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old", true)
        .unwrap();
    let invalid = br#"{"version":1,"cache_snapshots":[],"reading_states":[{"node_scope":"node","account_scope":"account","profile":"profile","article_key":"article","status":"unknown","updated_at_ms":1}]}"#;
    assert!(matches!(
        storage.import_snapshot(invalid),
        Err(StorageError::ExportInvalid)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );
    let oversized = vec![b'['; MAX_EXPORT_RECORDS * 1024 + 1];
    assert!(matches!(
        storage.import_snapshot(&oversized),
        Err(StorageError::ExportTooLarge)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );
}
