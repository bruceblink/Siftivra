use super::*;
use rusqlite::Connection;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static PROFILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn mismatched_pending_revision_is_rejected_without_mutating_files() {
    let profile = PrivateProfile::new();
    let (storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operation = queued(
        outbox
            .admit(&scope(), "article-a", ReadingStatus::Saved, 100)
            .expect("admit pending state"),
    );
    drop(outbox);
    drop(storage);
    let sidecar = outbox_path(&profile.database);
    Connection::open(&sidecar)
        .expect("open sidecar for corruption setup")
        .execute(
            "UPDATE outbox_revision SET revision = revision + 1
             WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
        )
        .expect("mismatch current revision number");
    assert_rejected_open_preserves_bytes(&profile, &sidecar);
}

#[test]
fn pending_row_must_match_revision_key_id_number_and_envelope() {
    let corruptions = [
        "UPDATE outbox_pending SET article_key = 'different-key'",
        "UPDATE outbox_pending SET revision = revision + 1",
        "UPDATE outbox_pending SET operation_id = 'synthetic-mismatch'",
        "UPDATE outbox_pending SET envelope = X'7B7D'",
    ];
    for corruption in corruptions {
        let profile = PrivateProfile::new();
        let (storage, mut outbox) =
            Storage::open_with_outbox(&profile.database).expect("open paired storage");
        queued(
            outbox
                .admit(&scope(), "article-a", ReadingStatus::Saved, 100)
                .expect("admit pending state"),
        );
        drop(outbox);
        drop(storage);
        let sidecar = outbox_path(&profile.database);
        Connection::open(&sidecar)
            .expect("open sidecar for corruption setup")
            .execute_batch(corruption)
            .expect("corrupt one pending-to-revision field");
        assert_rejected_open_preserves_bytes(&profile, &sidecar);
    }
}

#[test]
fn acknowledged_revision_cannot_have_a_pending_row() {
    let profile = PrivateProfile::new();
    let (storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operation = queued(
        outbox
            .admit(&scope(), "article-a", ReadingStatus::Saved, 100)
            .expect("admit pending state"),
    );
    drop(outbox);
    drop(storage);
    let sidecar = outbox_path(&profile.database);
    Connection::open(&sidecar)
        .expect("open sidecar for corruption setup")
        .execute(
            "UPDATE outbox_revision SET acknowledged = 1 WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
        )
        .expect("mark a still-pending revision acknowledged");
    assert_rejected_open_preserves_bytes(&profile, &sidecar);
}

#[test]
fn acknowledged_revision_envelope_must_match_its_key_and_identity_columns() {
    let profile = PrivateProfile::new();
    let scope = scope();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let first = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit first state"),
    );
    let second = queued(
        outbox
            .admit(&scope, "article-b", ReadingStatus::Read, 101)
            .expect("admit second state"),
    );
    for operation in [&first, &second] {
        storage
            .apply_outbox_operation(operation)
            .expect("apply state to main store");
        assert_eq!(
            storage
                .acknowledge_outbox_operation(&mut outbox, operation)
                .expect("acknowledge state"),
            ReadingAcknowledgeOutcome::Acknowledged
        );
    }
    let second_envelope: Vec<u8> = outbox
        .connection
        .query_row(
            "SELECT envelope FROM outbox_revision WHERE operation_id = ?1",
            [second.operation_id.to_string()],
            |row| row.get(0),
        )
        .expect("read second acknowledged envelope");
    outbox
        .connection
        .execute(
            "UPDATE outbox_revision SET envelope = ?1 WHERE operation_id = ?2",
            rusqlite::params![second_envelope, first.operation_id.to_string()],
        )
        .expect("copy valid but wrong envelope into first revision");
    let sidecar = outbox_path(&profile.database);
    drop(outbox);
    drop(storage);
    let main_before = fs::read(&profile.database).expect("read main database");
    let sidecar_before = fs::read(&sidecar).expect("read corrupted sidecar");

    assert!(matches!(
        ReadingOutbox::open_for_profile(&profile.database),
        Err(StorageError::OutboxInvalidOperation)
    ));
    assert!(
        fs::read(&profile.database).expect("read main after rejection") == main_before,
        "main database bytes changed after rejected Outbox open"
    );
    assert!(
        fs::read(&sidecar).expect("read sidecar after rejection") == sidecar_before,
        "sidecar bytes changed after rejected Outbox open"
    );
}

#[test]
fn pair_backup_rechecks_outbox_revision_integrity() {
    let profile = PrivateProfile::new();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operation = queued(
        outbox
            .admit(&scope(), "article-a", ReadingStatus::Saved, 100)
            .expect("admit pending state"),
    );
    outbox
        .connection
        .execute(
            "UPDATE outbox_revision SET operation_id = 'synthetic-mismatch'
             WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
        )
        .expect("mismatch revision operation ID");

    assert!(matches!(
        storage.export_pair_backup(&mut outbox),
        Err(StorageError::OutboxInvalidOperation)
    ));
}

#[test]
fn paired_main_store_attaches_to_an_already_open_outbox() {
    let profile = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&profile.database).expect("create initial pair");
    }

    let outbox = ReadingOutbox::open_for_profile(&profile.database)
        .expect("open Outbox independently before main store");
    let storage = Storage::open_paired_with_outbox(&profile.database, &outbox)
        .expect("attach matching main store to the existing Outbox handle");
    assert!(storage.read_pairing().expect("read main pairing").is_some());
}

#[test]
fn paired_main_store_rejects_outbox_from_another_profile_path() {
    let original = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&original.database).expect("create original pair");
    }
    let outbox = ReadingOutbox::open_for_profile(&original.database)
        .expect("open original Outbox independently");
    let copy = PrivateProfile::new();
    fs::copy(&original.database, &copy.database).expect("copy matching main database file");

    assert!(matches!(
        Storage::open_paired_with_outbox(&copy.database, &outbox),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert!(copy.database.exists());
}

#[test]
fn paired_main_store_refuses_missing_or_mismatched_pair_without_mutation() {
    let profile = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&profile.database).expect("create initial pair");
    }
    let outbox = ReadingOutbox::open_for_profile(&profile.database)
        .expect("open existing Outbox independently");
    let main_before = fs::read(&profile.database).expect("read main before mismatch");
    let sidecar = outbox_path(&profile.database);
    let sidecar_before = fs::read(&sidecar).expect("read Outbox before mismatch");
    let other_profile = PrivateProfile::new();
    let other_origin = {
        let (_storage, other_outbox) =
            Storage::open_with_outbox(&other_profile.database).expect("create other pair");
        other_outbox.origin_id().to_string()
    };
    Connection::open(&profile.database)
        .expect("open main for mismatch setup")
        .execute(
            "UPDATE reading_pairing SET origin_id = ?1 WHERE singleton = 1",
            [other_origin],
        )
        .expect("change main pairing identity");
    let mismatched_main = fs::read(&profile.database).expect("read mismatched main");

    assert!(matches!(
        Storage::open_paired_with_outbox(&profile.database, &outbox),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert_eq!(
        fs::read(&profile.database).expect("read main after mismatch rejection"),
        mismatched_main
    );
    assert_eq!(
        fs::read(&sidecar).expect("read Outbox after mismatch rejection"),
        sidecar_before
    );
    assert_ne!(mismatched_main, main_before);
}

#[test]
fn standalone_outbox_admits_during_main_lock_and_later_rejects_pair_mismatch() {
    let profile = PrivateProfile::new();
    let other_profile = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&profile.database).expect("create initial pair");
    }
    let other_origin = {
        let (_storage, outbox) =
            Storage::open_with_outbox(&other_profile.database).expect("create other pair");
        outbox.origin_id().to_string()
    };
    let blocker = Connection::open(&profile.database).expect("open main lock holder");
    blocker
        .busy_timeout(std::time::Duration::ZERO)
        .expect("disable main lock wait");
    blocker
        .execute_batch("BEGIN EXCLUSIVE;")
        .expect("hold main database lock");

    let mut outbox = ReadingOutbox::open_for_profile(&profile.database)
        .expect("open Outbox without opening locked main database");
    let operation = queued(
        outbox
            .admit(&scope(), "article-a", ReadingStatus::Saved, 100)
            .expect("durably admit while main is locked"),
    );
    let isolated_pending = outbox.pending().expect("read isolated pending");
    assert_eq!(isolated_pending.len(), 1);
    assert_eq!(isolated_pending.first(), Some(&operation));
    drop(outbox);
    blocker
        .execute_batch("ROLLBACK;")
        .expect("release main database lock");

    Connection::open(&profile.database)
        .expect("open main for mismatch setup")
        .execute(
            "UPDATE reading_pairing SET origin_id = ?1 WHERE singleton = 1",
            [other_origin],
        )
        .expect("change main pairing identity");
    let mut storage = Storage::open(&profile.database).expect("open mismatched main database");
    assert!(matches!(
        storage.apply_outbox_operation(&operation),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert_eq!(
        ReadingOutbox::open_for_profile(&profile.database)
            .expect("reopen standalone Outbox")
            .pending()
            .expect("read retained operation"),
        [operation]
    );
}

#[test]
fn missing_main_keeps_isolated_admission_durable_and_rejects_pair_application() {
    let profile = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&profile.database).expect("create initial pair");
    }
    let sidecar = outbox_path(&profile.database);
    let sidecar_before_admission = fs::read(&sidecar).expect("read initial sidecar bytes");
    let hidden_main = profile.directory.join("hidden-main-database");
    fs::rename(&profile.database, &hidden_main).expect("isolate the main database file");

    let mut outbox = ReadingOutbox::open_for_profile(&profile.database)
        .expect("open sidecar while main database is absent");
    let operation = queued(
        outbox
            .admit(&scope(), "article-a", ReadingStatus::Saved, 100)
            .expect("durably admit with main database absent"),
    );
    let pending = outbox.pending().expect("read isolated pending operation");
    assert_eq!(pending.len(), 1);
    assert_eq!(pending.first(), Some(&operation));
    drop(outbox);
    let sidecar_after_admission = fs::read(&sidecar).expect("read sidecar after admission");
    assert_ne!(sidecar_after_admission, sidecar_before_admission);

    assert!(matches!(
        Storage::open_with_outbox(&profile.database),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert!(!profile.database.exists());
    let mut unpaired_storage = Storage::open_in_memory().expect("open unpaired main store");
    assert!(matches!(
        unpaired_storage.apply_outbox_operation(&operation),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert!(
        fs::read(&sidecar).expect("read sidecar after rejected pair open")
            == sidecar_after_admission,
        "failed pair open or application changed sidecar bytes"
    );
    assert_eq!(
        ReadingOutbox::open_for_profile(&profile.database)
            .expect("reopen isolated Outbox")
            .pending()
            .expect("read retained pending operation"),
        [operation]
    );
}

fn assert_rejected_open_preserves_bytes(profile: &PrivateProfile, sidecar: &std::path::Path) {
    let main_before = fs::read(&profile.database).expect("read main database before rejection");
    let sidecar_before = fs::read(sidecar).expect("read sidecar before rejection");
    assert!(matches!(
        ReadingOutbox::open_for_profile(&profile.database),
        Err(StorageError::OutboxInvalidOperation)
    ));
    assert!(
        fs::read(&profile.database).expect("read main database after rejection") == main_before,
        "main database bytes changed after rejected Outbox open"
    );
    assert!(
        fs::read(sidecar).expect("read sidecar after rejection") == sidecar_before,
        "sidecar bytes changed after rejected Outbox open"
    );
}

fn queued(admission: OutboxAdmission) -> ReadingOutboxOperation {
    match admission {
        OutboxAdmission::DurablyQueued(operation) => operation,
        other => panic!("expected durable admission, got {other:?}"),
    }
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
            "siftivra-outbox-integrity-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .expect("create private profile");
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
        let _ = fs::remove_file(self.directory.join("hidden-main-database"));
        let _ = fs::remove_dir(&self.directory);
    }
}
