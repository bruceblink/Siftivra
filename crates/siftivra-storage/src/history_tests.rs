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
                "siftivra-history-{process}-{timestamp}-{sequence}.sqlite"
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    drop(file);
                    return Self { path };
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary history database: {error}"),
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
    StorageScope::new("node", "v1", "account", "profile", query).expect("valid scope")
}

fn history_scope(query: &str) -> HistorySearchScope {
    HistorySearchScope::new(HistorySearchScopeInput::new(
        "node",
        "v1",
        "account",
        "profile",
        query.to_owned(),
        30,
    ))
    .expect("valid history scope")
}

fn assert_history_snapshots_preserved(storage: &Storage, scopes: &[HistorySearchScope]) {
    for scope in scopes {
        assert_eq!(
            storage
                .get_history_search_snapshot(scope)
                .unwrap()
                .unwrap()
                .payload,
            b"other history cache"
        );
    }
}

pub(super) fn create_schema_v1_database(path: &std::path::Path) {
    let connection = rusqlite::Connection::open(path).unwrap();
    connection.execute_batch(
                "CREATE TABLE schema_version (version INTEGER PRIMARY KEY, applied_at_ms INTEGER NOT NULL); \
                 INSERT INTO schema_version (version, applied_at_ms) VALUES (1, 0); \
                 CREATE TABLE cache_snapshot ( \
                     node_scope TEXT NOT NULL, api_scope TEXT NOT NULL, account_scope TEXT NOT NULL, \
                     query_fingerprint TEXT NOT NULL, fetched_at_ms INTEGER NOT NULL, payload BLOB NOT NULL, \
                     complete INTEGER NOT NULL, PRIMARY KEY (node_scope, api_scope, account_scope, query_fingerprint) \
                 ); \
                 CREATE TABLE reading_state ( \
                     node_scope TEXT NOT NULL, account_scope TEXT NOT NULL, profile TEXT NOT NULL, \
                     article_key TEXT NOT NULL, status TEXT NOT NULL, updated_at_ms INTEGER NOT NULL, \
                     PRIMARY KEY (node_scope, account_scope, profile, article_key) \
                 ); \
                 INSERT INTO cache_snapshot VALUES ('node', 'v1', 'account', 'feed', 10, X'6F6C64', 1); \
                 INSERT INTO reading_state VALUES ('node', 'account', 'profile', 'article-old', 'read', 10);",
        )
        .unwrap();
}

#[test]
fn schema_v1_migrates_and_preserves_existing_rows() {
    let database = TempDatabase::new();
    let scope = scope("feed");
    create_schema_v1_database(&database.path);

    let storage = Storage::open(&database.path).unwrap();
    assert_eq!(storage.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(
        storage.get_cache_snapshot(&scope).unwrap().unwrap().payload,
        b"old"
    );
    assert_eq!(
        storage.get_reading_state(&scope, "article-old").unwrap(),
        ReadingStatus::Read
    );
    assert!(
        storage
            .get_history_search_snapshot(&history_scope("query"))
            .unwrap()
            .is_none()
    );

    drop(storage);
    let mut reopened = Storage::open(&database.path).unwrap();
    assert_eq!(reopened.schema_version().unwrap(), SCHEMA_VERSION);
    reopened
        .put_history_search_snapshot(&history_scope("query"), 20, b"migrated", true)
        .unwrap();
    assert_eq!(
        reopened
            .get_history_search_snapshot(&history_scope("query"))
            .unwrap()
            .unwrap()
            .payload,
        b"migrated"
    );
    let schema_rows: i64 = reopened
        .connection
        .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(schema_rows, 2);
}

#[test]
fn failed_schema_v1_migration_preserves_database_bytes_and_rows() {
    let database = TempDatabase::new();
    {
        let connection = rusqlite::Connection::open(&database.path).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE schema_version (version INTEGER PRIMARY KEY, applied_at_ms INTEGER NOT NULL); \
                 INSERT INTO schema_version (version, applied_at_ms) VALUES (1, 0); \
                 CREATE TABLE cache_snapshot ( \
                     node_scope TEXT NOT NULL, api_scope TEXT NOT NULL, account_scope TEXT NOT NULL, \
                     query_fingerprint TEXT NOT NULL, fetched_at_ms INTEGER NOT NULL, payload BLOB NOT NULL, \
                     complete INTEGER NOT NULL, PRIMARY KEY (node_scope, api_scope, account_scope, query_fingerprint) \
                 ); \
                 CREATE TABLE reading_state ( \
                     node_scope TEXT NOT NULL, account_scope TEXT NOT NULL, profile TEXT NOT NULL, \
                     article_key TEXT NOT NULL, status TEXT NOT NULL, updated_at_ms INTEGER NOT NULL, \
                     PRIMARY KEY (node_scope, account_scope, profile, article_key) \
                 ); \
                 CREATE TABLE history_search_snapshot (legacy_payload BLOB NOT NULL); \
                 INSERT INTO cache_snapshot VALUES ('node', 'v1', 'account', 'feed', 10, X'6F6C64', 1); \
                 INSERT INTO reading_state VALUES ('node', 'account', 'profile', 'article-old', 'read', 10); \
                 INSERT INTO history_search_snapshot VALUES (X'6C6567616379');",
            )
            .unwrap();
    }

    let before = fs::read(&database.path).unwrap();
    assert!(matches!(
        Storage::open(&database.path),
        Err(StorageError::Sqlite(_))
    ));
    assert_eq!(fs::read(&database.path).unwrap(), before);

    {
        let connection = rusqlite::Connection::open(&database.path).unwrap();
        assert_eq!(
            connection
                .query_row("SELECT MAX(version) FROM schema_version", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT payload FROM cache_snapshot WHERE query_fingerprint = 'feed'",
                    [],
                    |row| row.get::<_, Vec<u8>>(0),
                )
                .unwrap(),
            b"old"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT status FROM reading_state WHERE article_key = 'article-old'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
            "read"
        );
        assert_eq!(
            connection
                .query_row(
                    "SELECT name FROM pragma_table_info('history_search_snapshot') ORDER BY cid LIMIT 1",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .unwrap(),
            "legacy_payload"
        );
    }

    assert!(matches!(
        Storage::open(&database.path),
        Err(StorageError::Sqlite(_))
    ));
    assert_eq!(fs::read(&database.path).unwrap(), before);
}

#[test]
fn history_search_snapshots_are_bounded_and_scope_isolated() {
    let database = TempDatabase::new();
    let first = history_scope("rust release");
    let second = HistorySearchScope::new(
        HistorySearchScopeInput::new(
            "node",
            "v1",
            "account",
            "profile",
            "rust release".to_owned(),
            30,
        )
        .with_source_key("rust-blog")
        .with_since_key("1700000000000"),
    )
    .unwrap();
    let mut storage = Storage::open(&database.path).unwrap();
    assert_eq!(
        storage
            .put_history_search_snapshot(&first, 10, b"complete", true)
            .unwrap(),
        CacheWriteOutcome::Replaced
    );
    assert_eq!(
        storage
            .put_history_search_snapshot(&first, 20, b"partial", false)
            .unwrap(),
        CacheWriteOutcome::RetainedComplete
    );
    storage
        .put_history_search_snapshot(&second, 30, b"other", true)
        .unwrap();
    assert_eq!(
        storage
            .get_history_search_snapshot(&first)
            .unwrap()
            .unwrap()
            .payload,
        b"complete"
    );
    assert_eq!(
        storage
            .get_history_search_snapshot(&second)
            .unwrap()
            .unwrap()
            .payload,
        b"other"
    );
    drop(storage);
    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_history_search_snapshot(&first)
            .unwrap()
            .unwrap()
            .payload,
        b"complete"
    );
}

#[test]
fn history_search_scope_rejects_invalid_identity_and_bounds() {
    assert!(matches!(
        HistorySearchScope::new(HistorySearchScopeInput::new(
            "node",
            "v1",
            "account",
            "profile",
            " ".to_owned(),
            30,
        )),
        Err(StorageError::InvalidHistoryQuery)
    ));
    assert!(matches!(
        HistorySearchScope::new(HistorySearchScopeInput::new(
            "node",
            "v1",
            "account",
            "profile",
            "rust".to_owned(),
            0,
        )),
        Err(StorageError::InvalidHistoryLimit)
    ));
    assert!(matches!(
        HistorySearchScope::new(
            HistorySearchScopeInput::new("node", "v1", "account", "profile", "rust", 30)
                .with_source_key("bad\nsource"),
        ),
        Err(StorageError::InvalidHistoryKey)
    ));
}

#[test]
fn history_search_snapshot_expiration_is_scoped_and_reopen_stable() {
    let database = TempDatabase::new();
    let expired = history_scope("expired");
    let equal = history_scope("equal");
    let fresh = history_scope("fresh");
    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_history_search_snapshot(&expired, 10, b"expired", true)
        .unwrap();
    storage
        .put_history_search_snapshot(&equal, 20, b"equal", true)
        .unwrap();
    storage
        .put_history_search_snapshot(&fresh, 30, b"fresh", true)
        .unwrap();

    assert!(
        storage
            .expire_history_search_snapshot(&expired, 20)
            .unwrap()
    );
    assert!(!storage.expire_history_search_snapshot(&equal, 20).unwrap());
    assert!(storage.expire_history_search_snapshot(&fresh, 31).unwrap());
    assert!(
        storage
            .get_history_search_snapshot(&expired)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        storage
            .get_history_search_snapshot(&equal)
            .unwrap()
            .unwrap()
            .payload,
        b"equal"
    );
    assert!(
        storage
            .get_history_search_snapshot(&fresh)
            .unwrap()
            .is_none()
    );

    assert!(matches!(
        storage.expire_history_search_snapshot(&equal, -1),
        Err(StorageError::InvalidTimestamp)
    ));
    drop(storage);

    let reopened = Storage::open(&database.path).unwrap();
    assert!(
        reopened
            .get_history_search_snapshot(&expired)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        reopened
            .get_history_search_snapshot(&equal)
            .unwrap()
            .unwrap()
            .payload,
        b"equal"
    );
    assert!(
        reopened
            .get_history_search_snapshot(&fresh)
            .unwrap()
            .is_none()
    );
}

#[test]
fn snapshot_removal_is_scoped_and_preserves_reading_states_after_reopen() {
    let database = TempDatabase::new();
    let cache_scope = scope("feed");
    let other_cache_scope = scope("other-feed");
    let target_history_scope = history_scope("rust");
    let source_only_scope = HistorySearchScope::new(
        HistorySearchScopeInput::new("node", "v1", "account", "profile", "rust", 30)
            .with_source_key("rust-blog"),
    )
    .unwrap();
    let since_only_scope = HistorySearchScope::new(
        HistorySearchScopeInput::new("node", "v1", "account", "profile", "rust", 30)
            .with_since_key("1700000000000"),
    )
    .unwrap();
    let neighboring_history_scopes = [source_only_scope, since_only_scope];

    let mut storage = Storage::open(&database.path).unwrap();
    storage
        .put_cache_snapshot(&cache_scope, 10, b"feed cache", true)
        .unwrap();
    storage
        .put_cache_snapshot(&other_cache_scope, 20, b"other feed cache", true)
        .unwrap();
    storage
        .put_history_search_snapshot(&target_history_scope, 30, b"history cache", true)
        .unwrap();
    for neighbor in &neighboring_history_scopes {
        storage
            .put_history_search_snapshot(neighbor, 40, b"other history cache", true)
            .unwrap();
    }
    storage
        .set_reading_state(&cache_scope, "article-saved", ReadingStatus::Saved, 50)
        .unwrap();
    storage
        .set_reading_state(&cache_scope, "article-read", ReadingStatus::Read, 60)
        .unwrap();
    storage
        .set_reading_state(&cache_scope, "article-hidden", ReadingStatus::Hidden, 70)
        .unwrap();

    assert!(storage.remove_cache_snapshot(&cache_scope).unwrap());
    assert!(!storage.remove_cache_snapshot(&cache_scope).unwrap());
    assert!(storage.get_cache_snapshot(&cache_scope).unwrap().is_none());
    assert_eq!(
        storage
            .get_cache_snapshot(&other_cache_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"other feed cache"
    );
    assert_history_snapshots_preserved(&storage, &neighboring_history_scopes);

    assert!(
        storage
            .remove_history_search_snapshot(&target_history_scope)
            .unwrap()
    );
    assert!(
        !storage
            .remove_history_search_snapshot(&target_history_scope)
            .unwrap()
    );
    assert!(
        storage
            .get_history_search_snapshot(&target_history_scope)
            .unwrap()
            .is_none()
    );
    assert_history_snapshots_preserved(&storage, &neighboring_history_scopes);

    drop(storage);
    let reopened = Storage::open(&database.path).unwrap();
    assert!(reopened.get_cache_snapshot(&cache_scope).unwrap().is_none());
    assert_eq!(
        reopened
            .get_cache_snapshot(&other_cache_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"other feed cache"
    );
    assert!(
        reopened
            .get_history_search_snapshot(&target_history_scope)
            .unwrap()
            .is_none()
    );
    assert_history_snapshots_preserved(&reopened, &neighboring_history_scopes);
    assert_eq!(
        reopened
            .get_reading_state(&cache_scope, "article-saved")
            .unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(
        reopened
            .get_reading_state(&cache_scope, "article-read")
            .unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        reopened
            .get_reading_state(&cache_scope, "article-hidden")
            .unwrap(),
        ReadingStatus::Hidden
    );
}
