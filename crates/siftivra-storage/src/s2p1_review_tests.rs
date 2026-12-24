use super::*;
use rusqlite::{Connection, ErrorCode, params};
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static PROFILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn unknown_admission_blocks_same_and_other_keys_until_original_retry() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject uncertain commit");
    let unknown = match outbox.admit(&scope, "article-a", ReadingStatus::Saved, 100) {
        Ok(OutboxAdmission::Unknown(operation)) => operation,
        other => panic!("expected Unknown admission, got {other:?}"),
    };
    outbox
        .connection
        .commit_hook::<fn() -> bool>(None)
        .expect("remove uncertain commit hook");

    assert!(matches!(
        outbox.admit(&scope, "article-b", ReadingStatus::Read, 101),
        Err(StorageError::OutboxUnknownResolutionRequired)
    ));
    assert!(matches!(
        outbox.admit(&scope, "article-a", ReadingStatus::Hidden, 102),
        Err(StorageError::OutboxUnknownResolutionRequired)
    ));
    assert_eq!(
        outbox
            .retry_unknown(&unknown)
            .expect("retry original envelope"),
        OutboxAdmission::DurablyQueued(unknown.clone())
    );

    let other_key = queued(
        outbox
            .admit(&scope, "article-b", ReadingStatus::Read, 101)
            .expect("admission recovers after resolving Unknown"),
    );
    let same_key = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Hidden, 102)
            .expect("same-key admission recovers after resolving Unknown"),
    );
    assert_eq!(same_key.revision, unknown.revision + 1);
    assert_eq!(outbox.pending().expect("read pending operations").len(), 2);
    assert!(
        outbox
            .pending()
            .expect("read pending operations")
            .contains(&other_key)
    );
    assert!(
        outbox
            .pending()
            .expect("read pending operations")
            .contains(&same_key)
    );
}

#[test]
fn receipts_are_bounded_per_key_and_old_replay_is_superseded() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let mut first = None;
    let mut latest = None;
    for revision in 0..24 {
        let operation = queued(
            outbox
                .admit(&scope, "article-a", ReadingStatus::Saved, revision)
                .expect("admit next revision"),
        );
        if first.is_none() {
            first = Some(operation.clone());
        }
        assert_eq!(
            storage
                .apply_outbox_operation(&operation)
                .expect("apply next revision"),
            ReadingApplyOutcome::Applied
        );
        assert_eq!(
            storage
                .acknowledge_outbox_operation(&mut outbox, &operation)
                .expect("acknowledge current revision"),
            ReadingAcknowledgeOutcome::Acknowledged
        );
        assert_eq!(receipt_count(&storage), 1);
        latest = Some(operation);
    }
    let old = first.expect("first revision was created");
    let current = latest.expect("latest revision was created");

    assert_eq!(
        storage
            .apply_outbox_operation(&old)
            .expect("old revision must be recognized as superseded"),
        ReadingApplyOutcome::Superseded
    );
    assert_eq!(receipt_count(&storage), 1);
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read latest state"),
        current.status
    );
}

#[test]
fn schema_v3_receipts_migrate_to_scoped_bounded_receipts() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (old_operation, old_envelope, current_operation, current_envelope) = {
        let (mut storage, mut outbox) =
            Storage::open_with_outbox(&profile.database).expect("open paired storage");
        let old_operation = queued(
            outbox
                .admit(&scope, "article-a", ReadingStatus::Saved, 100)
                .expect("admit reading operation"),
        );
        assert_eq!(
            storage
                .apply_outbox_operation(&old_operation)
                .expect("apply first reading operation"),
            ReadingApplyOutcome::Applied
        );
        let old_envelope = receipt_envelope(&storage, &old_operation);
        storage
            .acknowledge_outbox_operation(&mut outbox, &old_operation)
            .expect("acknowledge first reading operation");
        let current_operation = queued(
            outbox
                .admit(&scope, "article-a", ReadingStatus::Read, 101)
                .expect("admit current reading operation"),
        );
        assert_eq!(
            storage
                .apply_outbox_operation(&current_operation)
                .expect("apply current reading operation"),
            ReadingApplyOutcome::Applied
        );
        let current_envelope = receipt_envelope(&storage, &current_operation);
        storage
            .acknowledge_outbox_operation(&mut outbox, &current_operation)
            .expect("acknowledge current reading operation");
        (
            old_operation,
            old_envelope,
            current_operation,
            current_envelope,
        )
    };
    let connection = Connection::open(&profile.database).expect("open synthetic v3 schema");
    connection
        .execute_batch(
            "DROP INDEX IF EXISTS reading_operation_receipt_key_idx;
             ALTER TABLE reading_operation_receipt RENAME TO reading_operation_receipt_v4;
             CREATE TABLE reading_operation_receipt (
                 operation_id TEXT PRIMARY KEY,
                 envelope BLOB NOT NULL,
                 applied_at_ms INTEGER NOT NULL CHECK (applied_at_ms >= 0)
             );
             DROP TABLE reading_operation_receipt_v4;
             DELETE FROM schema_version WHERE version > 3;",
        )
        .expect("restore old v3 receipt layout");
    for (operation, envelope) in [
        (&old_operation, &old_envelope),
        (&current_operation, &current_envelope),
    ] {
        connection
            .execute(
                "INSERT INTO reading_operation_receipt (operation_id, envelope, applied_at_ms)
                 VALUES (?1, ?2, ?3)",
                params![
                    operation.operation_id.to_string(),
                    envelope,
                    operation.updated_at_ms
                ],
            )
            .expect("insert v3 receipt row");
    }
    drop(connection);

    let mut storage = Storage::open(&profile.database).expect("migrate v3 receipt layout");
    assert_eq!(storage.schema_version().expect("read schema version"), 4);
    assert_eq!(receipt_count(&storage), 1);
    assert_eq!(
        storage
            .apply_outbox_operation(&current_operation)
            .expect("migrated current receipt remains idempotent"),
        ReadingApplyOutcome::AlreadyApplied
    );
    assert_eq!(
        storage
            .apply_outbox_operation(&old_operation)
            .expect("migrated old receipt is removed safely"),
        ReadingApplyOutcome::Superseded
    );
    assert_eq!(receipt_count(&storage), 1);
}

#[test]
fn locked_mismatched_sidecar_blocks_restore_without_changing_target_bytes() {
    let source = PrivateProfile::new();
    let target = PrivateProfile::new();
    let backup = {
        let (mut storage, mut outbox) =
            Storage::open_with_outbox(&source.database).expect("open backup source pair");
        storage
            .export_pair_backup(&mut outbox)
            .expect("export backup source pair")
    };
    let (_storage, _outbox) =
        Storage::open_with_outbox(&target.database).expect("create target pair");
    drop(_outbox);
    drop(_storage);
    let sidecar = outbox_path(&target.database);
    let mismatch = backup.manifest.origin_id.to_string();
    Connection::open(&sidecar)
        .expect("open target sidecar for mismatch setup")
        .execute(
            "UPDATE outbox_pairing SET origin_id = ?1 WHERE singleton = 1",
            [mismatch],
        )
        .expect("mismatch target sidecar identity");
    let main_before = fs::read(&target.database).expect("read target main bytes");
    let sidecar_before = fs::read(&sidecar).expect("read mismatched sidecar bytes");
    let canonical_sidecar = target
        .directory
        .canonicalize()
        .expect("canonicalize test profile")
        .join(sidecar.file_name().expect("sidecar has a filename"));
    let lock =
        ReadingOutbox::open(canonical_sidecar).expect("hold independent sidecar writer lock");

    assert!(matches!(
        super::pair_restore::restore_pair_backup_with_hook(&backup, &target.database, || Ok(())),
        Err(StorageError::OutboxBusy)
    ));
    assert_eq!(
        fs::read(&target.database).expect("read unchanged target main"),
        main_before
    );
    assert_eq!(
        fs::read(&sidecar).expect("read unchanged target sidecar"),
        sidecar_before
    );
    assert!(
        !fs::read_dir(&target.directory)
            .expect("read target profile directory")
            .any(|entry| {
                entry
                    .expect("read profile entry")
                    .file_name()
                    .to_string_lossy()
                    .contains(".quarantined")
            })
    );
    drop(lock);
}

#[test]
fn busy_main_write_leaves_reading_state_receipt_and_pending_unchanged() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let original = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit original state"),
    );
    storage
        .apply_outbox_operation(&original)
        .expect("apply original state");
    storage
        .acknowledge_outbox_operation(&mut outbox, &original)
        .expect("acknowledge original state");
    let pending = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Hidden, 101)
            .expect("admit pending state"),
    );
    let blocker = Connection::open(&profile.database).expect("open lock holder");
    blocker
        .busy_timeout(std::time::Duration::ZERO)
        .expect("disable lock-holder wait");
    blocker
        .execute_batch("BEGIN EXCLUSIVE;")
        .expect("hold main database write lock");
    storage
        .connection
        .busy_timeout(std::time::Duration::ZERO)
        .expect("disable storage wait");

    let result = storage.apply_outbox_operation(&pending);
    assert!(matches!(
        result,
        Err(StorageError::Sqlite(rusqlite::Error::SqliteFailure(failure, _)))
            if matches!(failure.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked)
    ));
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read unchanged state"),
        ReadingStatus::Saved
    );
    assert_eq!(receipt_count(&storage), 1);
    assert_eq!(outbox.pending().expect("read retained pending"), [pending]);
    blocker
        .execute_batch("ROLLBACK;")
        .expect("release main lock");
}

#[test]
fn unknown_main_commit_keeps_outbox_pending_and_replayable() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let original = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit original state"),
    );
    storage
        .apply_outbox_operation(&original)
        .expect("apply original state");
    storage
        .acknowledge_outbox_operation(&mut outbox, &original)
        .expect("acknowledge original state");
    let pending = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Read, 101)
            .expect("admit next state"),
    );
    storage
        .connection
        .commit_hook(Some(|| true))
        .expect("inject uncertain main commit result");

    assert_eq!(
        storage
            .apply_outbox_operation(&pending)
            .expect("uncertain commit is exposed"),
        ReadingApplyOutcome::Unknown
    );
    storage
        .connection
        .commit_hook::<fn() -> bool>(None)
        .expect("remove main commit hook");
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read state after rollback"),
        ReadingStatus::Saved
    );
    assert_eq!(receipt_count(&storage), 1);
    let pending_after = outbox.pending().expect("read pending after unknown");
    assert_eq!(pending_after.len(), 1);
    assert_eq!(pending_after.first(), Some(&pending));
    assert_eq!(
        storage
            .apply_outbox_operation(&pending)
            .expect("replay original operation after uncertain commit"),
        ReadingApplyOutcome::Applied
    );
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read replayed state"),
        ReadingStatus::Read
    );
    assert_eq!(receipt_count(&storage), 1);
    assert_eq!(
        outbox.pending().expect("read pending after replay"),
        [pending]
    );
}

#[test]
fn unknown_ack_commit_is_resolved_by_replaying_the_original_operation() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operation = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit reading operation"),
    );
    storage
        .apply_outbox_operation(&operation)
        .expect("apply operation before ACK");
    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject uncertain ACK commit");

    assert_eq!(
        storage
            .acknowledge_outbox_operation(&mut outbox, &operation)
            .expect("uncertain ACK commit must be explicit"),
        ReadingAcknowledgeOutcome::Unknown
    );
    outbox
        .connection
        .commit_hook::<fn() -> bool>(None)
        .expect("remove uncertain ACK commit hook");
    let pending_after_unknown = outbox.pending().expect("read pending after Unknown");
    assert_eq!(pending_after_unknown.len(), 1);
    assert_eq!(pending_after_unknown.first(), Some(&operation));
    assert!(matches!(
        outbox.admit(&scope, "article-b", ReadingStatus::Read, 101),
        Err(StorageError::OutboxUnknownResolutionRequired)
    ));
    assert_eq!(
        outbox
            .retry_unknown(&operation)
            .expect("read back original operation after uncertain ACK"),
        OutboxAdmission::DurablyQueued(operation.clone())
    );
    assert_eq!(
        storage
            .acknowledge_outbox_operation(&mut outbox, &operation)
            .expect("retry exact ACK after confirming pending"),
        ReadingAcknowledgeOutcome::Acknowledged
    );
    assert!(outbox.pending().expect("read pending after ACK").is_empty());
    assert!(matches!(
        outbox.retry_unknown(&operation),
        Err(StorageError::OutboxUnknownRetryNotCurrentSession)
    ));
}

#[test]
fn resolved_unknown_retries_do_not_accumulate_session_ids() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let mut resolved = Vec::new();
    for index in 0..32 {
        outbox
            .connection
            .commit_hook(Some(|| true))
            .expect("inject uncertain admission");
        let article_key = format!("article-{index:02}");
        let unknown = match outbox.admit(&scope, &article_key, ReadingStatus::Saved, index) {
            Ok(OutboxAdmission::Unknown(operation)) => operation,
            other => panic!("expected Unknown admission, got {other:?}"),
        };
        outbox
            .connection
            .commit_hook::<fn() -> bool>(None)
            .expect("remove uncertain admission hook");

        assert_eq!(
            outbox
                .retry_unknown(&unknown)
                .expect("resolve current Unknown"),
            OutboxAdmission::DurablyQueued(unknown.clone())
        );
        assert!(matches!(
            outbox.retry_unknown(&unknown),
            Err(StorageError::OutboxUnknownRetryNotCurrentSession)
        ));
        resolved.push(unknown);
    }
    for operation in &resolved {
        assert!(matches!(
            outbox.retry_unknown(operation),
            Err(StorageError::OutboxUnknownRetryNotCurrentSession)
        ));
    }
    assert_eq!(outbox.pending().expect("read pending states").len(), 32);
}

fn queued(admission: OutboxAdmission) -> ReadingOutboxOperation {
    match admission {
        OutboxAdmission::DurablyQueued(operation) => operation,
        other => panic!("expected durable admission, got {other:?}"),
    }
}

fn receipt_count(storage: &Storage) -> i64 {
    storage
        .connection
        .query_row(
            "SELECT COUNT(*) FROM reading_operation_receipt",
            [],
            |row| row.get(0),
        )
        .expect("count bounded operation receipts")
}

fn receipt_envelope(storage: &Storage, operation: &ReadingOutboxOperation) -> Vec<u8> {
    storage
        .connection
        .query_row(
            "SELECT envelope FROM reading_operation_receipt WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
            |row| row.get(0),
        )
        .expect("read operation receipt envelope")
}

fn scope() -> StorageScope {
    StorageScope::new("node-a", "v1", "account-a", "profile-a", "reading")
        .expect("valid storage scope")
}

fn outbox_path(main: &std::path::Path) -> PathBuf {
    let mut path = main.as_os_str().to_os_string();
    path.push(".reading-outbox.sqlite");
    PathBuf::from(path)
}

struct PrivateProfile {
    directory: PathBuf,
    database: PathBuf,
}

impl PrivateProfile {
    fn new() -> Self {
        let sequence = PROFILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let directory = std::env::temp_dir().join(format!(
            "siftivra-s2p1-review-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .expect("create private test profile");
        Self {
            database: directory.join("database.sqlite"),
            directory,
        }
    }
}

impl Drop for PrivateProfile {
    fn drop(&mut self) {
        for suffix in [
            "",
            "-journal",
            "-wal",
            "-shm",
            ".reading-outbox.sqlite",
            ".reading-outbox.sqlite-journal",
            ".reading-outbox.sqlite-wal",
            ".reading-outbox.sqlite-shm",
        ] {
            let mut path = self.database.as_os_str().to_os_string();
            path.push(suffix);
            let _ = fs::remove_file(PathBuf::from(path));
        }
        let _ = fs::remove_dir(&self.directory);
    }
}
