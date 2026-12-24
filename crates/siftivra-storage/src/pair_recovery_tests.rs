use super::*;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static PROFILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn complete_pair_backup_preserves_pending_and_verifies_manifest_hashes() {
    let source = PrivateProfile::new();
    let destination = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&source.database).expect("open source pair");
    let operation = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit pending state"),
    );
    let backup = storage
        .export_pair_backup(&mut outbox)
        .expect("export complete pair with pending state");
    assert_eq!(backup.manifest.origin_id, outbox.origin_id());
    assert_eq!(backup.manifest.pairing_epoch, outbox.pairing_epoch());
    let manifest_json = backup.manifest_json().expect("encode verified manifest");
    let restored_backup = ReadingPairBackup::from_parts(
        &manifest_json,
        backup.main_database.clone(),
        backup.outbox_database.clone(),
    )
    .expect("validate archived files and hashes");
    let archive = restored_backup
        .archive_bytes()
        .expect("encode single-file backup archive");
    assert_eq!(
        ReadingPairBackup::from_archive_bytes(&archive).expect("decode backup archive"),
        restored_backup
    );

    let outcome = Storage::recover_reading_pair_to_new_profile(
        PairRecoveryChoice::RestoreCompletePair(restored_backup),
        &destination.database,
    )
    .expect("restore complete pair into a new profile");
    assert!(matches!(
        outcome,
        PairRecoveryOutcome::RestoredCompletePair { .. }
    ));
    let (storage, outbox) =
        Storage::open_with_outbox(&destination.database).expect("open restored pair");
    assert_eq!(outbox.origin_id(), backup.manifest.origin_id);
    assert_eq!(outbox.pairing_epoch(), backup.manifest.pairing_epoch);
    assert_eq!(
        outbox.pending().expect("read restored pending"),
        [operation]
    );
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read restored main state"),
        ReadingStatus::Unread
    );
}

#[test]
fn recovery_quarantines_old_sidecar_and_preserves_its_bytes() {
    let source = PrivateProfile::new();
    let destination = PrivateProfile::new();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&source.database).expect("open source pair");
    let backup = storage
        .export_pair_backup(&mut outbox)
        .expect("export source pair");
    drop(outbox);
    drop(storage);

    let (_old_storage, _old_outbox) =
        Storage::open_with_outbox(&destination.database).expect("create old destination pair");
    drop(_old_outbox);
    drop(_old_storage);
    let old_sidecar_path = outbox_path(&destination.database);
    let old_main = fs::read(&destination.database).expect("read old main bytes");
    let old_sidecar = fs::read(&old_sidecar_path).expect("read old sidecar bytes");

    let outcome = Storage::recover_reading_pair_to_new_profile(
        PairRecoveryChoice::RestoreCompletePair(backup.clone()),
        &destination.database,
    )
    .expect("restore new pair and isolate old sidecar");
    let PairRecoveryOutcome::RestoredCompletePair {
        quarantined_files, ..
    } = outcome
    else {
        panic!("restore must report isolated old profile files")
    };
    let quarantined_main = quarantined_files
        .iter()
        .find(|path| {
            path.to_string_lossy()
                .contains("database.sqlite.quarantined")
        })
        .expect("old main was isolated");
    let quarantined_sidecar = quarantined_files
        .iter()
        .find(|path| {
            path.to_string_lossy()
                .contains("reading-outbox.sqlite.quarantined")
        })
        .expect("old sidecar was isolated");
    assert_eq!(
        fs::read(quarantined_main).expect("read isolated old main"),
        old_main
    );
    assert_eq!(
        fs::read(quarantined_sidecar).expect("read isolated old sidecar"),
        old_sidecar
    );
    let (_storage, outbox) =
        Storage::open_with_outbox(&destination.database).expect("open installed pair");
    assert_eq!(outbox.origin_id(), backup.manifest.origin_id);
}

#[test]
fn interrupted_restore_keeps_quarantined_pair_and_can_retry() {
    let source = PrivateProfile::new();
    let destination = PrivateProfile::new();
    let (mut source_storage, mut source_outbox) =
        Storage::open_with_outbox(&source.database).expect("open source pair");
    let backup = source_storage
        .export_pair_backup(&mut source_outbox)
        .expect("export source pair");
    let (old_storage, old_outbox) =
        Storage::open_with_outbox(&destination.database).expect("create old pair");
    drop(old_outbox);
    drop(old_storage);
    let old_main = fs::read(&destination.database).expect("read old main");
    let old_sidecar = fs::read(outbox_path(&destination.database)).expect("read old sidecar");

    assert!(matches!(
        super::pair_restore::restore_pair_backup_with_hook(&backup, &destination.database, || Err(
            StorageError::Aborted
        )),
        Err(StorageError::Aborted)
    ));
    assert!(!destination.database.exists());
    assert!(!outbox_path(&destination.database).exists());
    let quarantined = fs::read_dir(&destination.directory)
        .expect("read quarantined profile")
        .map(|entry| entry.expect("read profile entry").path())
        .collect::<Vec<_>>();
    assert!(quarantined.iter().any(|path| {
        path.to_string_lossy()
            .contains("database.sqlite.quarantined")
            && fs::read(path).is_ok_and(|bytes| bytes == old_main)
    }));
    assert!(quarantined.iter().any(|path| {
        path.to_string_lossy()
            .contains("reading-outbox.sqlite.quarantined")
            && fs::read(path).is_ok_and(|bytes| bytes == old_sidecar)
    }));

    let retry = Storage::recover_reading_pair_to_new_profile(
        PairRecoveryChoice::RestoreCompletePair(backup.clone()),
        &destination.database,
    )
    .expect("retry restore using the verified pair backup");
    assert!(matches!(
        retry,
        PairRecoveryOutcome::RestoredCompletePair { .. }
    ));
    let (_storage, outbox) =
        Storage::open_with_outbox(&destination.database).expect("open retried pair");
    assert_eq!(outbox.origin_id(), backup.manifest.origin_id);
}

#[test]
fn default_cancel_leaves_main_and_sidecar_bytes_unchanged() {
    let profile = PrivateProfile::new();
    let (_storage, _outbox) =
        Storage::open_with_outbox(&profile.database).expect("create original pair");
    drop(_outbox);
    drop(_storage);
    let main_before = fs::read(&profile.database).expect("read main before cancel");
    let sidecar_before =
        fs::read(outbox_path(&profile.database)).expect("read sidecar before cancel");

    assert_eq!(
        Storage::recover_reading_pair_to_new_profile(
            PairRecoveryChoice::default(),
            &profile.database,
        )
        .expect("cancel recovery"),
        PairRecoveryOutcome::Cancelled
    );
    assert_eq!(
        fs::read(&profile.database).expect("read main after cancel"),
        main_before
    );
    assert_eq!(
        fs::read(outbox_path(&profile.database)).expect("read sidecar after cancel"),
        sidecar_before
    );
}

#[test]
fn legacy_json_v2_starts_a_new_pair_and_quarantines_old_sidecar() {
    let legacy = PrivateProfile::new();
    let destination = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let legacy_snapshot = {
        let mut storage = Storage::open(&legacy.database).expect("open unpaired legacy storage");
        storage
            .set_reading_state(&scope, "legacy-article", ReadingStatus::Read, 100)
            .expect("write legacy state");
        storage
            .export_snapshot()
            .expect("export legacy v2 snapshot")
    };
    let (old_storage, old_outbox) =
        Storage::open_with_outbox(&destination.database).expect("create destination old pair");
    let old_origin = old_outbox.origin_id();
    drop(old_outbox);
    drop(old_storage);
    fs::remove_file(&destination.database).expect("remove old main file only");
    let old_sidecar_path = outbox_path(&destination.database);
    let old_sidecar = fs::read(&old_sidecar_path).expect("read old sidecar");

    let outcome = Storage::recover_reading_pair_to_new_profile(
        PairRecoveryChoice::StartNewPairFromJsonV2(legacy_snapshot),
        &destination.database,
    )
    .expect("import v2 into a new pair");
    let PairRecoveryOutcome::StartedNewPair {
        origin_id,
        pairing_epoch,
        quarantined_files,
    } = outcome
    else {
        panic!("v2 import must return a new identity and quarantine")
    };
    let quarantined = quarantined_files
        .iter()
        .find(|path| {
            path.to_string_lossy()
                .contains("reading-outbox.sqlite.quarantined")
        })
        .expect("old sidecar was isolated");
    assert_ne!(origin_id, old_origin);
    assert_eq!(pairing_epoch, 1);
    let quarantined_bytes = fs::read(quarantined).expect("read quarantined sidecar");
    assert!(
        quarantined_bytes == old_sidecar,
        "quarantined sidecar changed, old bytes={}, new bytes={}, old hash={}, new hash={}",
        old_sidecar.len(),
        quarantined_bytes.len(),
        sha256_for_test(&old_sidecar),
        sha256_for_test(&quarantined_bytes)
    );
    let (storage, outbox) =
        Storage::open_with_outbox(&destination.database).expect("open new pair");
    assert_eq!(outbox.origin_id(), origin_id);
    assert_eq!(outbox.pairing_epoch(), 1);
    assert_eq!(
        storage
            .get_reading_state(&scope, "legacy-article")
            .expect("read imported legacy state"),
        ReadingStatus::Read
    );
}

#[test]
fn backup_hash_mismatch_fails_before_destination_changes() {
    let source = PrivateProfile::new();
    let destination = PrivateProfile::new();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&source.database).expect("open source pair");
    let mut backup = storage
        .export_pair_backup(&mut outbox)
        .expect("export source pair");
    backup.main_database.push(0);

    assert!(matches!(
        Storage::recover_reading_pair_to_new_profile(
            PairRecoveryChoice::RestoreCompletePair(backup),
            &destination.database,
        ),
        Err(StorageError::OutboxPairBackupInvalid)
    ));
    assert!(!destination.database.exists());
    assert!(!outbox_path(&destination.database).exists());
}

#[test]
fn quick_check_rejects_corrupt_staged_main_or_outbox_before_target_changes() {
    let source = PrivateProfile::new();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&source.database).expect("open source pair");
    let original = storage
        .export_pair_backup(&mut outbox)
        .expect("export source pair");

    for corrupt_main in [true, false] {
        let destination = PrivateProfile::new();
        let mut backup = original.clone();
        if corrupt_main {
            backup.main_database[0] = 0;
            backup.manifest.main_sha256 = sha256_for_test(&backup.main_database);
        } else {
            backup.outbox_database[0] = 0;
            backup.manifest.outbox_sha256 = sha256_for_test(&backup.outbox_database);
        }
        assert!(
            Storage::recover_reading_pair_to_new_profile(
                PairRecoveryChoice::RestoreCompletePair(backup),
                &destination.database,
            )
            .is_err()
        );
        assert!(!destination.database.exists());
        assert!(!outbox_path(&destination.database).exists());
    }
}

#[test]
fn clear_all_reading_states_advances_both_pairing_epochs() {
    let profile = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operation = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit reading state"),
    );
    storage
        .apply_outbox_operation(&operation)
        .expect("apply state before clear");
    let old_origin = outbox.origin_id();

    assert_eq!(
        storage
            .clear_all_reading_states_with_outbox(&mut outbox)
            .expect("clear both paired stores"),
        2
    );
    assert_eq!(outbox.origin_id(), old_origin);
    assert_eq!(outbox.pairing_epoch(), 2);
    assert!(
        outbox
            .pending()
            .expect("read pending after clear")
            .is_empty()
    );
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read state after clear"),
        ReadingStatus::Unread
    );
    let revisions: i64 = storage
        .connection
        .query_row("SELECT COUNT(*) FROM reading_state_revision", [], |row| {
            row.get(0)
        })
        .expect("read cleared main revisions");
    assert_eq!(revisions, 0);
    let receipts: i64 = storage
        .connection
        .query_row(
            "SELECT COUNT(*) FROM reading_operation_receipt",
            [],
            |row| row.get(0),
        )
        .expect("read cleared operation receipts");
    assert_eq!(receipts, 0);
    assert!(
        fs::read_dir(&profile.directory)
            .expect("read profile directory after clear")
            .all(|entry| !entry
                .expect("read profile entry")
                .file_name()
                .to_string_lossy()
                .ends_with(".backup"))
    );
    drop(outbox);
    drop(storage);

    let (reopened, outbox) =
        Storage::open_with_outbox(&profile.database).expect("reopen reset pair");
    assert_eq!(outbox.origin_id(), old_origin);
    assert_eq!(outbox.pairing_epoch(), 2);
    assert_eq!(
        reopened
            .get_reading_state(&scope, "article-a")
            .expect("read cleared state after reopen"),
        ReadingStatus::Unread
    );
}

#[test]
fn clear_all_refuses_an_unresolved_unknown_without_changing_either_database() {
    let profile = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject uncertain admission commit");
    let unknown = outbox
        .admit(&scope, "article-a", ReadingStatus::Saved, 100)
        .expect("produce Unknown admission");
    assert!(matches!(unknown, OutboxAdmission::Unknown(_)));
    outbox
        .connection
        .commit_hook::<fn() -> bool>(None)
        .expect("remove commit hook");

    assert!(matches!(
        storage.clear_all_reading_states_with_outbox(&mut outbox),
        Err(StorageError::OutboxPendingExport)
    ));
    assert_eq!(outbox.pairing_epoch(), 1);
    assert!(outbox.pending().expect("read pending rows").is_empty());
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read unchanged main state"),
        ReadingStatus::Unread
    );
    assert!(
        fs::read_dir(&profile.directory)
            .expect("read profile directory")
            .all(|entry| !entry
                .expect("read profile entry")
                .file_name()
                .to_string_lossy()
                .ends_with(".backup"))
    );
}

#[test]
fn failed_pair_reset_keeps_a_verified_recovery_archive() {
    let profile = PrivateProfile::new();
    let recovery = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operation = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("admit reading state"),
    );
    storage
        .apply_outbox_operation(&operation)
        .expect("apply state before reset failure");
    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject outbox reset commit failure");

    let backup_path = match storage.clear_all_reading_states_with_outbox(&mut outbox) {
        Err(StorageError::OutboxPairResetFailed { backup_path }) => backup_path,
        Err(error) => panic!("unexpected clear-all error: {error:?}"),
        Ok(_) => panic!("failed Outbox commit must not report a completed reset"),
    };
    let backup = ReadingPairBackup::from_archive_bytes(
        &fs::read(&backup_path).expect("read persisted recovery archive"),
    )
    .expect("verify persisted recovery archive");
    assert_eq!(backup.manifest.origin_id, outbox.origin_id());
    assert_eq!(backup.manifest.pairing_epoch, 1);

    drop(outbox);
    drop(storage);
    assert!(matches!(
        Storage::open_with_outbox(&profile.database),
        Err(StorageError::OutboxPairMismatch)
    ));
    let outcome = Storage::recover_reading_pair_to_new_profile(
        PairRecoveryChoice::RestoreCompletePair(backup),
        &recovery.database,
    )
    .expect("restore the preserved pre-reset pair");
    assert!(matches!(
        outcome,
        PairRecoveryOutcome::RestoredCompletePair { .. }
    ));
    let (restored, restored_outbox) =
        Storage::open_with_outbox(&recovery.database).expect("open recovered pair");
    assert_eq!(restored_outbox.pairing_epoch(), 1);
    assert_eq!(
        restored
            .get_reading_state(&scope, "article-a")
            .expect("read restored reading state"),
        ReadingStatus::Saved
    );
}

fn queued(admission: OutboxAdmission) -> ReadingOutboxOperation {
    match admission {
        OutboxAdmission::DurablyQueued(operation) => operation,
        OutboxAdmission::AlreadyAcknowledged(_) | OutboxAdmission::Unknown(_) => {
            panic!("test admission must be durably queued")
        }
    }
}

fn reading_scope(node: &str, account: &str, profile: &str) -> StorageScope {
    StorageScope::new(node, "v1", account, profile, "reading").expect("valid reading scope")
}

fn outbox_path(database: &std::path::Path) -> PathBuf {
    let mut path = database.as_os_str().to_os_string();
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
            "siftivra-pair-recovery-{}-{timestamp}-{sequence}",
            std::process::id()
        ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&directory)
            .expect("create private profile");
        let database = directory.join("database.sqlite");
        Self {
            directory,
            database,
        }
    }
}

impl Drop for PrivateProfile {
    fn drop(&mut self) {
        for path in [
            self.database.clone(),
            outbox_path(&self.database),
            append_suffix(&self.database, "-wal"),
            append_suffix(&self.database, "-shm"),
            append_suffix(&self.database, "-journal"),
            append_suffix(&outbox_path(&self.database), "-wal"),
            append_suffix(&outbox_path(&self.database), "-shm"),
            append_suffix(&outbox_path(&self.database), "-journal"),
        ] {
            let _ = fs::remove_file(path);
        }
        if let Ok(entries) = fs::read_dir(&self.directory) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
                if let Ok(nested) = fs::read_dir(entry.path()) {
                    for child in nested.flatten() {
                        let _ = fs::remove_file(child.path());
                    }
                    let _ = fs::remove_dir(entry.path());
                }
            }
        }
        let _ = fs::remove_dir(&self.directory);
    }
}

fn append_suffix(path: &std::path::Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

fn sha256_for_test(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};

    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}
