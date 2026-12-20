//! Versioned JSON export and import for the S2 storage foundation.
//!
//! The format is intentionally small and explicit. It is validated before any
//! database mutation, then imported with one SQLite transaction.

use std::collections::BTreeSet;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use super::{
    MAX_ARTICLE_KEY_LENGTH, MAX_CACHE_PAYLOAD_BYTES, MAX_SCOPE_LENGTH, Storage, StorageError,
    StorageScope, valid_text,
};

pub(crate) const EXPORT_VERSION: u32 = 1;
const MAX_EXPORT_RECORDS: usize = 100_000;
const MAX_EXPORT_BYTES: usize = MAX_EXPORT_RECORDS * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportEnvelope {
    version: u32,
    cache_snapshots: Vec<ExportCacheSnapshot>,
    reading_states: Vec<ExportReadingState>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportCacheSnapshot {
    node_scope: String,
    api_scope: String,
    account_scope: String,
    query_fingerprint: String,
    fetched_at_ms: i64,
    payload: Vec<u8>,
    complete: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportReadingState {
    node_scope: String,
    account_scope: String,
    profile: String,
    article_key: String,
    status: String,
    updated_at_ms: i64,
}

pub(crate) fn export_snapshot(storage: &Storage) -> Result<Vec<u8>, StorageError> {
    let mut cache_snapshots = Vec::new();
    let mut statement = storage.connection.prepare(
        "SELECT node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete \
         FROM cache_snapshot ORDER BY node_scope, api_scope, account_scope, query_fingerprint \
         LIMIT ?1",
    )?;
    let limit = i64::try_from(MAX_EXPORT_RECORDS + 1).expect("export record bound fits SQLite");
    let rows = statement.query_map([limit], |row| {
        Ok(ExportCacheSnapshot {
            node_scope: row.get(0)?,
            api_scope: row.get(1)?,
            account_scope: row.get(2)?,
            query_fingerprint: row.get(3)?,
            fetched_at_ms: row.get(4)?,
            payload: row.get(5)?,
            complete: row.get::<_, i64>(6)? != 0,
        })
    })?;
    for row in rows {
        cache_snapshots.push(row?);
    }

    let mut reading_states = Vec::new();
    let mut statement = storage.connection.prepare(
        "SELECT node_scope, account_scope, profile, article_key, status, updated_at_ms \
         FROM reading_state ORDER BY node_scope, account_scope, profile, article_key \
         LIMIT ?1",
    )?;
    let rows = statement.query_map([limit], |row| {
        Ok(ExportReadingState {
            node_scope: row.get(0)?,
            account_scope: row.get(1)?,
            profile: row.get(2)?,
            article_key: row.get(3)?,
            status: row.get(4)?,
            updated_at_ms: row.get(5)?,
        })
    })?;
    for row in rows {
        reading_states.push(row?);
    }

    if cache_snapshots.len() > MAX_EXPORT_RECORDS || reading_states.len() > MAX_EXPORT_RECORDS {
        return Err(StorageError::ExportTooLarge);
    }
    let envelope = ExportEnvelope {
        version: EXPORT_VERSION,
        cache_snapshots,
        reading_states,
    };
    validate_envelope(&envelope)?;
    let bytes = serde_json::to_vec(&envelope).map_err(|_| StorageError::ExportDecode)?;
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(StorageError::ExportTooLarge);
    }
    Ok(bytes)
}

pub(crate) fn import_snapshot(storage: &mut Storage, bytes: &[u8]) -> Result<(), StorageError> {
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(StorageError::ExportTooLarge);
    }
    let envelope: ExportEnvelope =
        serde_json::from_slice(bytes).map_err(|_| StorageError::ExportDecode)?;
    validate_envelope(&envelope)?;

    storage.write_transaction(|transaction| {
        transaction.execute("DELETE FROM cache_snapshot", [])?;
        transaction.execute("DELETE FROM reading_state", [])?;
        for cache in &envelope.cache_snapshots {
            transaction.execute(
                "INSERT INTO cache_snapshot (node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    cache.node_scope,
                    cache.api_scope,
                    cache.account_scope,
                    cache.query_fingerprint,
                    cache.fetched_at_ms,
                    cache.payload,
                    i64::from(cache.complete),
                ],
            )?;
        }
        for reading in &envelope.reading_states {
            transaction.execute(
                "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    reading.node_scope,
                    reading.account_scope,
                    reading.profile,
                    reading.article_key,
                    reading.status,
                    reading.updated_at_ms,
                ],
            )?;
        }
        Ok(())
    })
}

fn validate_envelope(envelope: &ExportEnvelope) -> Result<(), StorageError> {
    if envelope.version != EXPORT_VERSION {
        return Err(StorageError::ExportUnsupportedVersion {
            version: envelope.version,
        });
    }
    if envelope.cache_snapshots.len() > MAX_EXPORT_RECORDS
        || envelope.reading_states.len() > MAX_EXPORT_RECORDS
    {
        return Err(StorageError::ExportTooLarge);
    }

    let mut cache_keys = BTreeSet::new();
    for cache in &envelope.cache_snapshots {
        let scope = StorageScope::new(
            cache.node_scope.clone(),
            cache.api_scope.clone(),
            cache.account_scope.clone(),
            "export",
            cache.query_fingerprint.clone(),
        )
        .map_err(|_| StorageError::ExportInvalid)?;
        if !scope.valid()
            || cache.fetched_at_ms < 0
            || cache.payload.len() > MAX_CACHE_PAYLOAD_BYTES
            || !cache_keys.insert((
                cache.node_scope.as_str(),
                cache.api_scope.as_str(),
                cache.account_scope.as_str(),
                cache.query_fingerprint.as_str(),
            ))
        {
            return Err(StorageError::ExportInvalid);
        }
    }

    let mut reading_keys = BTreeSet::new();
    for reading in &envelope.reading_states {
        if !valid_text(&reading.node_scope, MAX_SCOPE_LENGTH)
            || !valid_text(&reading.account_scope, MAX_SCOPE_LENGTH)
            || !valid_text(&reading.profile, MAX_SCOPE_LENGTH)
            || !valid_text(&reading.article_key, MAX_ARTICLE_KEY_LENGTH)
            || reading.updated_at_ms < 0
            || !matches!(reading.status.as_str(), "read" | "saved" | "hidden")
            || !reading_keys.insert((
                reading.node_scope.as_str(),
                reading.account_scope.as_str(),
                reading.profile.as_str(),
                reading.article_key.as_str(),
            ))
        {
            return Err(StorageError::ExportInvalid);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::ReadingStatus;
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

    #[test]
    fn export_import_round_trip_is_stable_across_reopen() {
        let database = TempDatabase::new();
        let first = scope("feed-a");
        let second = scope("feed-b");
        let exported = {
            let mut storage = Storage::open(&database.path).unwrap();
            storage
                .put_cache_snapshot(&first, 10, b"cache-a", true)
                .unwrap();
            storage
                .set_reading_state(&second, "article-b", ReadingStatus::Saved, 20)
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
        assert_eq!(reopened_target.export_snapshot().unwrap(), exported);
    }

    #[test]
    fn import_replacement_is_stable_after_reopen() {
        let source_database = TempDatabase::new();
        let target_database = TempDatabase::new();
        let imported_scope = scope("imported");
        let old_scope = scope("old");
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
        assert_eq!(reopened.export_snapshot().unwrap(), exported);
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
}
