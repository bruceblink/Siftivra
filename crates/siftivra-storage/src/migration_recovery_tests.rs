use super::history_tests::create_schema_v1_database;
use super::test_support::{TempDatabase, scope};
use super::*;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const PROBE_ENV: &str = "SIFTIVRA_STORAGE_MIGRATION_PROBE";

#[test]
fn interrupted_schema_migration_reopens_and_preserves_rows() {
    let database = TempDatabase::new();
    create_schema_v1_database(&database.path);
    interrupt_schema_migration(&database.path);

    // Open with SQLite first to recover any hot journal and inspect the
    // uncommitted schema before invoking the production migration again.
    let recovered = rusqlite::Connection::open(&database.path).unwrap();
    let version: i64 = recovered
        .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(version, 1);
    let integrity: String = recovered
        .query_row("PRAGMA integrity_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(integrity, "ok");
    let history_table_exists: bool = recovered
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'history_search_snapshot')",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!history_table_exists);
    drop(recovered);

    let data_scope = scope("node", "feed");
    let history_scope = HistorySearchScope::new(HistorySearchScopeInput::new(
        "node",
        "v1",
        "account",
        "profile",
        "rust".to_owned(),
        30,
    ))
    .unwrap();
    let mut storage = Storage::open(&database.path).unwrap();
    assert_eq!(storage.schema_version().unwrap(), SCHEMA_VERSION);
    assert_eq!(
        storage
            .get_cache_snapshot(&data_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"old"
    );
    assert_eq!(
        storage
            .get_reading_state(&data_scope, "article-old")
            .unwrap(),
        ReadingStatus::Read
    );
    storage
        .put_history_search_snapshot(&history_scope, 20, b"migrated", true)
        .unwrap();
    drop(storage);

    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_reading_state(&data_scope, "article-old")
            .unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        reopened
            .get_cache_snapshot(&data_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"old"
    );
    assert_eq!(
        reopened
            .get_history_search_snapshot(&history_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"migrated"
    );
    let versions: i64 = reopened
        .connection
        .query_row("SELECT COUNT(*) FROM schema_version", [], |row| row.get(0))
        .unwrap();
    assert_eq!(versions, 2);
    assert_eq!(reopened.schema_version().unwrap(), SCHEMA_VERSION);
}

fn interrupt_schema_migration(path: &Path) {
    let reader = rusqlite::Connection::open(path).unwrap();
    let journal_mode: String = reader
        .query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))
        .unwrap();
    assert_eq!(journal_mode, "delete");
    reader.execute_batch("BEGIN").unwrap();
    let version: i64 = reader
        .query_row("SELECT MAX(version) FROM schema_version", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(version, 1);

    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "migration_recovery_tests::migration_probe_child",
            "--nocapture",
        ])
        .env(PROBE_ENV, path)
        .spawn()
        .expect("start migration probe");
    // The read transaction holds a shared lock. The migration can write its
    // rollback journal, but cannot commit while this reader remains open.
    let journal = path.with_extension("sqlite-journal");
    let deadline = Instant::now() + Duration::from_secs(5);
    let journal_written = loop {
        if fs::metadata(&journal).is_ok_and(|metadata| metadata.len() > 512) {
            break true;
        }
        if child.try_wait().expect("poll migration probe").is_some() || Instant::now() >= deadline {
            break false;
        }
        thread::sleep(Duration::from_millis(5));
    };
    if !journal_written {
        let _ = child.kill();
        let _ = child.wait();
        panic!("migration probe did not write a rollback journal");
    }
    child.kill().expect("interrupt migration with SIGKILL");
    let status = child.wait().expect("wait for migration probe");
    assert_eq!(status.signal(), Some(9));
    reader.execute_batch("ROLLBACK").unwrap();
}

#[test]
fn migration_probe_child() {
    let Some(path) = std::env::var_os(PROBE_ENV) else {
        return;
    };
    Storage::open(path).expect("migration probe should remain blocked until interrupted");
}
