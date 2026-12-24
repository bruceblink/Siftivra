use super::*;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static PROFILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn outbox_pair_and_pending_operation_survive_reopen() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let operation = {
        let (_storage, mut outbox) =
            Storage::open_with_outbox(&profile.database).expect("open paired storage");
        assert_eq!(outbox.pairing_epoch(), 1);
        let admission = outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit reading state");
        match admission {
            OutboxAdmission::DurablyQueued(operation) => operation,
            OutboxAdmission::AlreadyAcknowledged(_) => {
                panic!("new operation cannot already be acknowledged")
            }
            OutboxAdmission::Unknown(_) => panic!("successful commit must be durable"),
        }
    };

    let (storage, outbox) =
        Storage::open_with_outbox(&profile.database).expect("reopen paired storage");
    assert_eq!(outbox.origin_id(), operation.origin_id);
    assert_eq!(outbox.pairing_epoch(), operation.pairing_epoch);
    assert_eq!(
        outbox.pending().expect("read pending operations"),
        [operation]
    );
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read main store"),
        ReadingStatus::Unread
    );
}

#[test]
fn outbox_applies_reading_state_and_acknowledges_exact_operation() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let unknown = unknown_operation(&mut outbox, &scope, "article-a");
    let operation = queued(
        outbox
            .retry_unknown(&unknown)
            .expect("resolve current session uncertain admission"),
    );

    assert_eq!(
        storage
            .apply_outbox_operation(&operation)
            .expect("apply operation to main store"),
        ReadingApplyOutcome::Applied
    );
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read applied state"),
        ReadingStatus::Saved
    );
    assert_eq!(
        storage
            .acknowledge_outbox_operation(&mut outbox, &operation)
            .expect("acknowledge receipted operation"),
        ReadingAcknowledgeOutcome::Acknowledged
    );
    assert!(matches!(
        outbox.retry_unknown(&operation),
        Err(StorageError::OutboxUnknownRetryNotCurrentSession)
    ));
    assert!(
        outbox
            .pending()
            .expect("read pending operations")
            .is_empty()
    );
}

#[test]
fn acknowledgement_requires_a_matching_main_store_receipt() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let unknown = unknown_operation(&mut outbox, &scope, "article-a");
    let operation = queued(
        outbox
            .retry_unknown(&unknown)
            .expect("resolve current session uncertain admission"),
    );

    assert!(matches!(
        storage.acknowledge_outbox_operation(&mut outbox, &operation),
        Err(StorageError::OutboxReceiptMissing)
    ));
    assert_eq!(
        outbox.pending().expect("read pending operations"),
        [operation]
    );
}

#[test]
fn failed_ack_is_recovered_from_receipt_and_does_not_delete_newer_pending() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let first = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("queue initial state"),
    );
    storage
        .apply_outbox_operation(&first)
        .expect("apply initial operation");
    outbox
        .connection
        .execute_batch(
            "CREATE TRIGGER reject_outbox_ack BEFORE DELETE ON outbox_pending BEGIN SELECT RAISE(ABORT, 'injected ack failure'); END;",
        )
        .expect("inject isolated ACK failure");
    assert!(matches!(
        storage.acknowledge_outbox_operation(&mut outbox, &first),
        Err(StorageError::Sqlite(_))
    ));
    let pending_after_error = outbox.pending().expect("read pending after DELETE error");
    assert_eq!(pending_after_error.len(), 1);
    assert_eq!(pending_after_error.first(), Some(&first));
    outbox
        .connection
        .execute_batch("DROP TRIGGER reject_outbox_ack")
        .expect("remove isolated ACK failure");

    drop(outbox);
    drop(storage);
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("reopen paired storage");
    assert_eq!(
        storage
            .apply_outbox_operation(&first)
            .expect("receipt makes replay idempotent"),
        ReadingApplyOutcome::AlreadyApplied
    );
    let second = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Read, 90)
            .expect("queue newer state"),
    );
    assert_eq!(
        storage
            .acknowledge_outbox_operation(&mut outbox, &first)
            .expect("old ACK is matched by exact ID and revision"),
        ReadingAcknowledgeOutcome::NotAcknowledged
    );
    assert_eq!(outbox.pending().expect("read pending operations"), [second]);
}

#[test]
fn coalesced_state_uses_newer_revision_and_old_revision_cannot_overwrite_it() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let first = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("queue saved state"),
    );
    let second = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Read, 90)
            .expect("queue newer logical state after clock rollback"),
    );

    assert!(second.revision > first.revision);
    let pending = outbox.pending().expect("read pending operations");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0], second);
    assert_eq!(
        storage
            .apply_outbox_operation(&second)
            .expect("apply latest state"),
        ReadingApplyOutcome::Applied
    );
    assert_eq!(
        storage
            .apply_outbox_operation(&first)
            .expect("ignore stale state"),
        ReadingApplyOutcome::Superseded
    );
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read latest state"),
        ReadingStatus::Read
    );
}

#[test]
fn unknown_admission_retry_reuses_original_operation_id_and_revision() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject uncertain commit result");
    let unknown = match outbox
        .admit(&scope, "article-a", ReadingStatus::Saved, 100)
        .expect("commit hook returns an unknown admission")
    {
        OutboxAdmission::Unknown(operation) => operation,
        OutboxAdmission::DurablyQueued(_) => panic!("rejected commit cannot report durable"),
        OutboxAdmission::AlreadyAcknowledged(_) => {
            panic!("new operation cannot already be acknowledged")
        }
    };
    outbox
        .connection
        .commit_hook::<fn() -> bool>(None)
        .expect("remove commit hook");

    let retried = queued(
        outbox
            .retry_unknown(&unknown)
            .expect("retry original operation after uncertain commit"),
    );
    assert_eq!(retried, unknown);
    assert_eq!(
        outbox.pending().expect("read pending operations"),
        [unknown]
    );
}

#[test]
fn unread_tombstone_keeps_revision_after_reopen() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let saved = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("queue saved state"),
    );
    let unread = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Unread, 90)
            .expect("queue unread state"),
    );
    storage
        .apply_outbox_operation(&unread)
        .expect("apply unread tombstone");
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read unread state"),
        ReadingStatus::Unread
    );

    drop(outbox);
    let (mut reopened, _outbox) =
        Storage::open_with_outbox(&profile.database).expect("reopen paired storage");
    assert_eq!(
        reopened
            .apply_outbox_operation(&saved)
            .expect("reject stale saved operation"),
        ReadingApplyOutcome::Superseded
    );
    assert_eq!(
        reopened
            .get_reading_state(&scope, "article-a")
            .expect("read state after reopen"),
        ReadingStatus::Unread
    );
}

#[test]
fn existing_profile_directory_permissions_are_not_changed() {
    use std::os::unix::fs::PermissionsExt;

    let profile = PrivateProfile::new();
    fs::set_permissions(&profile.directory, fs::Permissions::from_mode(0o750))
        .expect("set non-private test directory mode");
    let result = Storage::open_with_outbox(&profile.database);
    assert!(matches!(result, Err(StorageError::OutboxUnsafePath)));
    assert_eq!(
        fs::metadata(&profile.directory)
            .expect("read profile directory metadata")
            .permissions()
            .mode()
            & 0o7777,
        0o750
    );
}

#[test]
fn second_outbox_writer_is_rejected_while_first_writer_holds_exclusive_lock() {
    let profile = PrivateProfile::new();
    let (_first_storage, first_outbox) =
        Storage::open_with_outbox(&profile.database).expect("open first writer");
    let second = Storage::open_with_outbox(&profile.database);
    match second {
        Err(StorageError::OutboxBusy) => {}
        Err(error) => panic!("unexpected second writer error: {error:?}"),
        Ok(_) => panic!("second writer unexpectedly opened"),
    }
    drop(first_outbox);
    assert!(Storage::open_with_outbox(&profile.database).is_ok());
}

#[test]
fn outbox_rejects_symlink_sidecar_and_preserves_target() {
    use std::os::unix::fs::symlink;

    let profile = PrivateProfile::new();
    let target = profile.directory.join("preserved.sqlite");
    fs::write(&target, b"preserve this file").expect("create sidecar target");
    symlink(&target, outbox_path(&profile.database)).expect("create sidecar symlink");

    assert!(matches!(
        Storage::open_with_outbox(&profile.database),
        Err(StorageError::OutboxUnsafePath)
    ));
    assert_eq!(
        fs::read(target).expect("read preserved target"),
        b"preserve this file"
    );
}

#[test]
fn outbox_envelope_limit_is_checked_before_admission() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new(
        "🦊".repeat(160),
        "v1",
        "🦊".repeat(160),
        "🦊".repeat(160),
        "reading",
    )
    .expect("maximum Unicode scope is valid");
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");

    assert!(matches!(
        outbox.admit(&scope, &"🦊".repeat(512), ReadingStatus::Saved, 100),
        Err(StorageError::OutboxEnvelopeTooLarge)
    ));
    assert!(
        outbox
            .pending()
            .expect("read pending operations")
            .is_empty()
    );
}

#[test]
fn outbox_scope_capacity_rejects_257th_distinct_reading_key() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    for index in 0..256 {
        let article_key = format!("article-{index:03}");
        outbox
            .admit(&scope, &article_key, ReadingStatus::Saved, index)
            .expect("queue within key capacity");
    }

    assert!(matches!(
        outbox.admit(&scope, "article-over-capacity", ReadingStatus::Saved, 300),
        Err(StorageError::OutboxCapacity)
    ));
    assert_eq!(
        outbox.pending().expect("read pending operations").len(),
        256
    );
}

#[test]
fn unknown_retry_can_only_resolve_once_and_changed_payload_fails_closed() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let first = unknown_operation(&mut outbox, &scope, "article-a");
    let duplicate = queued(
        outbox
            .retry_unknown(&first)
            .expect("retry identical operation"),
    );
    assert_eq!(first, duplicate);
    assert!(matches!(
        outbox.retry_unknown(&first),
        Err(StorageError::OutboxUnknownRetryNotCurrentSession)
    ));
    let mut changed_payload = first;
    changed_payload.status = ReadingStatus::Hidden;
    assert!(matches!(
        outbox.retry_unknown(&changed_payload),
        Err(StorageError::OutboxInvalidOperation)
    ));
}

#[test]
fn missing_pending_row_without_ack_marker_is_not_retried_as_acknowledged() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let unknown = unknown_operation(&mut outbox, &scope, "article-a");
    let operation = queued(
        outbox
            .retry_unknown(&unknown)
            .expect("resolve current session uncertain admission"),
    );
    outbox
        .connection
        .execute(
            "DELETE FROM outbox_pending WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
        )
        .expect("simulate a missing pending row without ACK");

    assert!(matches!(
        outbox.retry_unknown(&operation),
        Err(StorageError::OutboxUnknownRetryNotCurrentSession)
    ));
}

#[test]
fn same_operation_id_with_different_valid_envelope_fails_closed() {
    let profile = PrivateProfile::new();
    let scope = StorageScope::new("node-a", "v1", "local", "default", "reading")
        .expect("reading scope is valid");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let unknown = unknown_operation(&mut outbox, &scope, "article-a");
    let operation = queued(
        outbox
            .retry_unknown(&unknown)
            .expect("resolve current session uncertain admission"),
    );
    let mut changed_envelope: serde_json::Value = outbox
        .connection
        .query_row(
            "SELECT envelope FROM outbox_pending WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .map(|bytes| serde_json::from_slice(&bytes).expect("decode synthetic envelope"))
        .expect("read pending envelope");
    changed_envelope["status"] = serde_json::Value::String("hidden".to_owned());
    let changed_envelope =
        serde_json::to_vec(&changed_envelope).expect("encode changed synthetic envelope");
    outbox
        .connection
        .execute(
            "UPDATE outbox_pending SET envelope = ?1 WHERE operation_id = ?2",
            rusqlite::params![changed_envelope, operation.operation_id.to_string()],
        )
        .expect("replace pending payload for conflict test");

    assert!(matches!(
        outbox.retry_unknown(&operation),
        Err(StorageError::OutboxUnknownRetryNotCurrentSession)
    ));
    storage
        .apply_outbox_operation(&operation)
        .expect("persist the original envelope receipt");
    assert!(matches!(
        storage.acknowledge_outbox_operation(&mut outbox, &operation),
        Err(StorageError::OutboxOperationConflict)
    ));
    assert_eq!(
        outbox.pending().expect("read mismatched pending row").len(),
        1
    );
}

fn queued(admission: OutboxAdmission) -> ReadingOutboxOperation {
    match admission {
        OutboxAdmission::DurablyQueued(operation) => operation,
        OutboxAdmission::AlreadyAcknowledged(_) => {
            panic!("new operation cannot already be acknowledged")
        }
        OutboxAdmission::Unknown(_) => panic!("successful commit must be durable"),
    }
}

fn unknown_operation(
    outbox: &mut ReadingOutbox,
    scope: &StorageScope,
    article_key: &str,
) -> ReadingOutboxOperation {
    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject uncertain commit result");
    let admission = outbox
        .admit(scope, article_key, ReadingStatus::Saved, 100)
        .expect("commit hook returns an uncertain result");
    outbox
        .connection
        .commit_hook::<fn() -> bool>(None)
        .expect("remove commit hook");
    match admission {
        OutboxAdmission::Unknown(operation) => operation,
        OutboxAdmission::DurablyQueued(_) => panic!("rejected commit cannot report durable"),
        OutboxAdmission::AlreadyAcknowledged(_) => {
            panic!("new operation cannot already be acknowledged")
        }
    }
}

fn outbox_path(database: &std::path::Path) -> PathBuf {
    let mut name = database.file_name().expect("database filename").to_owned();
    name.push(".reading-outbox.sqlite");
    database.parent().expect("database parent").join(name)
}

struct PrivateProfile {
    directory: PathBuf,
    database: PathBuf,
}

impl PrivateProfile {
    fn new() -> Self {
        use std::os::unix::fs::DirBuilderExt;

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let sequence = PROFILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!(
            "siftivra-outbox-test-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .expect("create private test profile");
        let database = directory.join("database.sqlite");
        Self {
            directory,
            database,
        }
    }
}

impl Drop for PrivateProfile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.database);
        let _ = fs::remove_file(outbox_path(&self.database));
        let _ = fs::remove_file(self.database.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.database.with_extension("sqlite-shm"));
        let _ = fs::remove_file(self.database.with_extension("sqlite-journal"));
        let _ = fs::remove_file(outbox_path(&self.database).with_extension("sqlite-journal"));
        let _ = fs::remove_dir(&self.directory);
    }
}
