use super::ReadingStatus;
use super::{HistorySearchScope, HistorySearchScopeInput, Storage, StorageError, StorageScope};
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
                "siftivra-export-version-{process}-{timestamp}-{sequence}.sqlite"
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
        HistorySearchScopeInput::new("node", "v1", "account", "profile", query, 30)
            .with_source_key("hackernews")
            .with_since_key("1700000000000"),
    )
    .unwrap()
}

#[test]
fn v2_rejects_missing_history_field_without_mutation() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    let history = history_scope("existing-history");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&scope, 10, b"old-cache", true)
        .unwrap();
    storage
        .put_history_search_snapshot(&history, 10, br#"{"items":[0]}"#, true)
        .unwrap();

    let missing_history = br#"{"version":2,"cache_snapshots":[],"reading_states":[]}"#;
    assert!(matches!(
        storage.import_snapshot(missing_history),
        Err(StorageError::ExportInvalid)
    ));
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old-cache"
    );
    assert_eq!(
        storage
            .get_history_search_snapshot(&history)
            .unwrap()
            .unwrap()
            .payload,
        br#"{"items":[0]}"#
    );
}

#[test]
fn legacy_v1_import_survives_reopen_and_reexports_v2() {
    let database = TempDatabase::new();
    let imported_scope = scope("legacy-feed");
    let imported_reading_scope = scope("legacy-reading");
    let mut storage = Storage::open(&database.path).unwrap();
    let legacy = serde_json::json!({
        "version": 1,
        "cache_snapshots": [{
            "node_scope": "node",
            "api_scope": "v1",
            "account_scope": "account",
            "query_fingerprint": "legacy-feed",
            "fetched_at_ms": 10,
            "payload": [108, 101, 103, 97, 99, 121],
            "complete": true
        }],
        "reading_states": [{
            "node_scope": "node",
            "account_scope": "account",
            "profile": "profile",
            "article_key": "article-legacy",
            "status": "saved",
            "updated_at_ms": 20
        }]
    });

    storage
        .import_snapshot(&serde_json::to_vec(&legacy).unwrap())
        .unwrap();
    assert_eq!(
        storage
            .get_cache_snapshot(&imported_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"legacy"
    );
    assert_eq!(
        storage
            .get_reading_state(&imported_reading_scope, "article-legacy")
            .unwrap(),
        ReadingStatus::Saved
    );
    drop(storage);

    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&imported_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"legacy"
    );
    assert_eq!(
        reopened
            .get_reading_state(&imported_reading_scope, "article-legacy")
            .unwrap(),
        ReadingStatus::Saved
    );
    let exported: serde_json::Value =
        serde_json::from_slice(&reopened.export_snapshot().unwrap()).unwrap();
    assert_eq!(exported["version"], 2);
    assert_eq!(exported["history_search_snapshots"], serde_json::json!([]));
}

#[test]
fn sqlite_full_during_import_rolls_back_all_tables_after_reopen() {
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
    let page_count: i64 = storage
        .connection
        .pragma_query_value(None, "page_count", |row| row.get(0))
        .unwrap();
    storage
        .connection
        .pragma_update(None, "max_page_count", page_count)
        .unwrap();

    let imported = serde_json::to_vec(&serde_json::json!({
        "version": 2,
        "cache_snapshots": [{
            "node_scope": "node",
            "api_scope": "v1",
            "account_scope": "account",
            "query_fingerprint": "feed",
            "fetched_at_ms": 20,
            "payload": vec![b'x'; 64 * 1024],
            "complete": true
        }],
        "reading_states": [{
            "node_scope": "node",
            "account_scope": "account",
            "profile": "profile",
            "article_key": "article-new",
            "status": "saved",
            "updated_at_ms": 20
        }],
        "history_search_snapshots": [{
            "node_scope": "node",
            "api_scope": "v1",
            "account_scope": "account",
            "profile": "profile",
            "query": "imported-history",
            "source_key": "hackernews",
            "since_key": "1700000000000",
            "limit": 30,
            "fetched_at_ms": 20,
            "payload": vec![b'y'; 64 * 1024],
            "complete": true
        }]
    }))
    .unwrap();

    let result = storage.import_snapshot(&imported);
    assert!(matches!(
        result,
        Err(StorageError::Sqlite(rusqlite::Error::SqliteFailure(error, _)))
            if error.code == rusqlite::ErrorCode::DiskFull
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
