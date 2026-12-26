//! Exercise explicit upgrades against the original version 1 table definitions.

use std::sync::atomic::{AtomicU64, Ordering};

use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use uuid::Uuid;

use super::*;
use crate::{ReadingCommand, ReadingOutcome, ReadingReceipt, ReadingScope};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

struct Profile(PathBuf);

impl Profile {
    fn new() -> Self {
        loop {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("siftivra-upgrade-test-{}-{id}", std::process::id()));
            match ReadingStore::create(&path) {
                Ok(store) => {
                    drop(store);
                    return Self(path);
                }
                Err(ReadingStoreError::AlreadyExists) => continue,
                Err(error) => panic!("cannot create test profile: {error}"),
            }
        }
    }

    fn connection(&self) -> Connection {
        connect(
            &self.0.canonicalize().unwrap().join(READING_DB_FILE),
            OpenFlags::SQLITE_OPEN_READ_WRITE,
        )
        .unwrap()
    }

    fn version_one(&self) {
        let connection = self.connection();
        connection
            .pragma_update(None, "foreign_keys", true)
            .unwrap();
        connection
            .execute_batch("DROP TABLE receipts; DROP TABLE decisions;")
            .unwrap();
        // Version 1 differs only in the maximum encoded scope length.
        connection
            .execute_batch(&READING_SCHEMA.replace("3316", "3092"))
            .unwrap();
        connection
            .pragma_update(None, "user_version", PREVIOUS_VERSION)
            .unwrap();
        let sql: String = connection
            .query_row(
                "SELECT sql FROM sqlite_master WHERE name='decisions'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(sql.contains("3092"));
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn command(id: u128, scope: &ReadingScope, revision: u64) -> ReadingCommand {
    ReadingCommand::new(
        Uuid::from_u128(id),
        scope.clone(),
        CanonicalArticleUrl::parse("https://articles.example/a").unwrap(),
        revision,
        ReadingDecision::Saved(Some(10)),
    )
    .unwrap()
}

fn scope(node: &str) -> ReadingScope {
    ReadingScope::new(
        "https://service.example/api",
        node,
        "account",
        "profile",
        "source",
    )
    .unwrap()
}

fn receipt(id: u128, revision: u64) -> ReadingReceipt {
    ReadingReceipt {
        operation_id: Uuid::from_u128(id),
        revision,
    }
}

fn assert_foreign_keys(connection: &Connection) {
    let invalid: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!invalid);
}

#[test]
fn upgrade_preserves_v1_state_and_receipts_and_accepts_maximum_scope() {
    let profile = Profile::new();
    profile.version_one();
    let old_scope = scope(&"a".repeat(256));
    let operation = command(1, &old_scope, 0);
    let mut store = ReadingStore::open(&profile.0).unwrap();
    assert_eq!(
        store.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );

    let endpoint = format!("https://a/{}", "x".repeat(2048 - "https://a/".len()));
    let label = "x".repeat(256);
    let large = ReadingScope::new(endpoint, "汉".repeat(160), &label, &label, &label).unwrap();
    assert_eq!(large.key().len(), 3316);
    let large_operation = command(2, &large, 0);
    assert_eq!(
        store.apply(&large_operation),
        Err(ReadingStoreError::InvalidScope)
    );
    assert_eq!(store.receipt(&large_operation), Ok(None));
    drop(store);
    assert_eq!(verify_markers(&profile.connection()), Ok(PREVIOUS_VERSION));

    ReadingStore::upgrade(&profile.0).unwrap();
    ReadingStore::upgrade(&profile.0).unwrap();
    let connection = profile.connection();
    assert_eq!(verify_markers(&connection), Ok(SCHEMA_VERSION));
    assert_foreign_keys(&connection);
    drop(connection);
    let mut reopened = ReadingStore::open(&profile.0).unwrap();
    assert_eq!(reopened.receipt(&operation), Ok(Some(receipt(1, 1))));
    assert_eq!(
        reopened.apply(&operation),
        Ok(ReadingOutcome::Replayed(receipt(1, 1)))
    );
    assert_eq!(
        reopened.apply(&large_operation),
        Ok(ReadingOutcome::Committed(receipt(2, 1)))
    );
    drop(reopened);
    let reopened = ReadingStore::open(&profile.0).unwrap();
    assert_eq!(reopened.receipt(&large_operation), Ok(Some(receipt(2, 1))));
    assert_eq!(
        reopened
            .load(&old_scope, &operation.article)
            .unwrap()
            .decisions
            .saved_at_ms,
        Some(10)
    );
    assert_eq!(
        reopened
            .load(&large, &large_operation.article)
            .unwrap()
            .revision,
        1
    );
}

#[test]
fn failed_upgrade_rolls_back_renames_and_preserves_receipts() {
    let profile = Profile::new();
    profile.version_one();
    let operation = command(1, &scope("node"), 0);
    let mut store = ReadingStore::open(&profile.0).unwrap();
    store.apply(&operation).unwrap();
    drop(store);
    let connection = profile.connection();
    // The second rename fails after the first one has been attempted.
    connection
        .execute_batch("CREATE TABLE previous_decisions (id INTEGER);")
        .unwrap();
    drop(connection);
    assert_eq!(
        ReadingStore::upgrade(&profile.0),
        Err(ReadingStoreError::Database)
    );
    let connection = profile.connection();
    assert_eq!(verify_markers(&connection), Ok(PREVIOUS_VERSION));
    assert_foreign_keys(&connection);
    drop(connection);
    let mut reopened = ReadingStore::open(&profile.0).unwrap();
    assert_eq!(
        reopened.apply(&operation),
        Ok(ReadingOutcome::Replayed(receipt(1, 1)))
    );
}

#[test]
fn upgrade_rejects_foreign_markers_without_changing_the_database() {
    let profile = Profile::new();
    let connection = profile.connection();
    connection
        .pragma_update(None, "application_id", 123)
        .unwrap();
    drop(connection);
    let path = profile.0.join(READING_DB_FILE);
    let before = fs::read(&path).unwrap();
    assert_eq!(
        ReadingStore::upgrade(&profile.0),
        Err(ReadingStoreError::WrongStore)
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn node_validation_preserves_legacy_labels_and_discovery_limits() {
    assert!(ReadingScope::new("https://a", "a".repeat(256), "a", "p", "s").is_ok());
    assert!(ReadingScope::new("https://a", "汉".repeat(160), "a", "p", "s").is_ok());
    assert!(ReadingScope::new("https://a", "汉".repeat(161), "a", "p", "s").is_err());
    assert!(ReadingScope::new("https://a", "", "a", "p", "s").is_err());
    assert!(ReadingScope::new("https://a", "node\n", "a", "p", "s").is_err());
    assert!(ReadingScope::new("https://a", "node", "汉".repeat(86), "p", "s").is_err());
}
