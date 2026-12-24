use super::*;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static PROFILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[test]
fn identical_article_keys_remain_isolated_across_node_account_and_profile_scopes() {
    let profile = PrivateProfile::new();
    let scopes = [
        reading_scope("node-a", "account-a", "profile-a"),
        reading_scope("node-b", "account-a", "profile-a"),
        reading_scope("node-a", "account-b", "profile-a"),
        reading_scope("node-a", "account-a", "profile-b"),
    ];
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let operations = scopes
        .iter()
        .map(|scope| {
            let operation = queued(
                outbox
                    .admit(scope, "same-article", ReadingStatus::Saved, 100)
                    .expect("admit scoped reading state"),
            );
            assert_eq!(operation.revision, 1);
            operation
        })
        .collect::<Vec<_>>();

    let pending = outbox.pending().expect("read scoped pending operations");
    assert_eq!(pending.len(), scopes.len());
    for operation in &operations {
        assert_eq!(
            storage
                .apply_outbox_operation(operation)
                .expect("apply scoped reading state"),
            ReadingApplyOutcome::Applied
        );
    }
    for scope in &scopes {
        assert_eq!(
            storage
                .get_reading_state(scope, "same-article")
                .expect("read scoped state"),
            ReadingStatus::Saved
        );
    }
}

#[test]
fn pairing_missing_or_mismatched_sidecar_fails_closed() {
    let missing = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&missing.database).expect("create initial pair");
    }
    let main_before = fs::read(&missing.database).expect("read main database before rejection");
    fs::remove_file(outbox_path(&missing.database)).expect("remove sidecar for missing-pair test");
    assert!(matches!(
        Storage::open_with_outbox(&missing.database),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert_eq!(
        fs::read(&missing.database).expect("read main database after rejection"),
        main_before
    );

    let mismatched = PrivateProfile::new();
    {
        let (_storage, _outbox) =
            Storage::open_with_outbox(&mismatched.database).expect("create another pair");
    }
    let connection = rusqlite::Connection::open(outbox_path(&mismatched.database))
        .expect("open isolated sidecar for mismatch setup");
    connection
        .execute(
            "UPDATE outbox_pairing SET pairing_epoch = pairing_epoch + 1 WHERE singleton = 1",
            [],
        )
        .expect("create sidecar pairing mismatch");
    drop(connection);
    let sidecar_before =
        fs::read(outbox_path(&mismatched.database)).expect("read mismatched sidecar");
    assert!(matches!(
        Storage::open_with_outbox(&mismatched.database),
        Err(StorageError::OutboxPairMismatch)
    ));
    assert_eq!(
        fs::read(outbox_path(&mismatched.database)).expect("read sidecar after rejection"),
        sidecar_before
    );
}

#[test]
fn schema_v1_main_database_migrates_and_reopens_with_a_paired_outbox() {
    let profile = PrivateProfile::new();
    super::history_tests::create_schema_v1_database(&profile.database);
    let scope = reading_scope("node", "account", "profile");
    let origin_id = {
        let (storage, outbox) = Storage::open_with_outbox(&profile.database)
            .expect("migrate old database and create pairing");
        assert_eq!(
            storage.schema_version().expect("read migrated schema"),
            SCHEMA_VERSION
        );
        assert_eq!(
            storage
                .get_reading_state(&scope, "article-old")
                .expect("read preserved legacy state"),
            ReadingStatus::Read
        );
        outbox.origin_id()
    };
    let (storage, outbox) =
        Storage::open_with_outbox(&profile.database).expect("reopen migrated pairing");
    assert_eq!(
        storage.schema_version().expect("read reopened schema"),
        SCHEMA_VERSION
    );
    assert_eq!(outbox.origin_id(), origin_id);
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-old")
            .expect("read preserved state after reopen"),
        ReadingStatus::Read
    );
}

#[test]
fn paired_storage_rejects_direct_reading_mutations() {
    let profile = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (mut storage, outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");

    assert!(matches!(
        storage.set_reading_state(&scope, "article-a", ReadingStatus::Saved, 100),
        Err(StorageError::PairedReadingMutationRequiresOutbox)
    ));
    assert!(matches!(
        storage.remove_reading_state(&scope, "article-a"),
        Err(StorageError::PairedReadingMutationRequiresOutbox)
    ));
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read unchanged state"),
        ReadingStatus::Unread
    );
    assert!(
        outbox
            .pending()
            .expect("read pending operations")
            .is_empty()
    );
}

#[test]
fn equal_revision_with_a_different_operation_fails_closed() {
    let profile = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let original = queued(
        outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("queue original operation"),
    );
    assert_eq!(
        storage
            .apply_outbox_operation(&original)
            .expect("apply original revision"),
        ReadingApplyOutcome::Applied
    );

    let mut changed_bytes = original.operation_id.into_bytes();
    changed_bytes[15] ^= 1;
    let changed_id = uuid::Uuid::from_bytes(changed_bytes);
    let mut envelope: serde_json::Value = outbox
        .connection
        .query_row(
            "SELECT envelope FROM outbox_pending WHERE operation_id = ?1",
            [original.operation_id.to_string()],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .map(|bytes| serde_json::from_slice(&bytes).expect("decode original envelope"))
        .expect("read original envelope");
    envelope["operation_id"] = serde_json::Value::String(changed_id.to_string());
    envelope["status"] = serde_json::Value::String("hidden".to_owned());
    let envelope = serde_json::to_vec(&envelope).expect("encode conflicting envelope");
    outbox
        .connection
        .execute(
            "UPDATE outbox_pending SET operation_id = ?1, envelope = ?2 WHERE operation_id = ?3",
            rusqlite::params![
                changed_id.to_string(),
                envelope,
                original.operation_id.to_string()
            ],
        )
        .expect("replace pending row with a valid conflicting operation");
    let conflicting = outbox
        .pending()
        .expect("decode conflicting pending operation")
        .pop()
        .expect("one pending operation remains");

    assert_eq!(conflicting.revision, original.revision);
    assert_ne!(conflicting.operation_id, original.operation_id);
    assert!(matches!(
        storage.apply_outbox_operation(&conflicting),
        Err(StorageError::OutboxOperationConflict)
    ));
    assert_eq!(
        storage
            .get_reading_state(&scope, "article-a")
            .expect("read state after conflict"),
        ReadingStatus::Saved
    );
}

#[test]
fn unknown_retry_from_a_previous_outbox_session_is_rejected() {
    let profile = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let unknown = {
        let (_storage, mut outbox) =
            Storage::open_with_outbox(&profile.database).expect("open paired storage");
        outbox
            .connection
            .commit_hook(Some(|| true))
            .expect("inject uncertain commit result");
        match outbox
            .admit(&scope, "article-a", ReadingStatus::Saved, 100)
            .expect("record uncertain admission")
        {
            OutboxAdmission::Unknown(operation) => operation,
            _ => panic!("commit hook must return an uncertain admission"),
        }
    };
    let (_storage, mut reopened) =
        Storage::open_with_outbox(&profile.database).expect("reopen paired storage");

    assert!(
        reopened
            .pending()
            .expect("read pending after reopen")
            .is_empty()
    );
    assert!(matches!(
        reopened.retry_unknown(&unknown),
        Err(StorageError::OutboxUnknownRetryNotCurrentSession)
    ));
}

#[test]
fn aggregate_payload_limit_rejects_an_additional_envelope_at_one_mib() {
    let profile = PrivateProfile::new();
    let scope = reading_scope("node-a", "account-a", "profile-a");
    let (_storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    outbox
        .connection
        .execute(
            "INSERT INTO outbox_pending (operation_id, revision, node_scope, account_scope, profile, article_key, envelope) VALUES ('synthetic-limit-row', 1, 'node-a', 'account-a', 'profile-a', 'synthetic-limit-row', ?1)",
            [vec![0_u8; 1024 * 1024]],
        )
        .expect("seed exact aggregate limit with synthetic envelope bytes");

    assert!(matches!(
        outbox.admit(&scope, "next-article", ReadingStatus::Saved, 100),
        Err(StorageError::OutboxPayloadTooLarge)
    ));
}

#[test]
fn outbox_database_is_created_with_mode_0600() {
    let profile = PrivateProfile::new();
    let (_storage, _outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    assert_eq!(
        fs::metadata(outbox_path(&profile.database))
            .expect("read outbox metadata")
            .permissions()
            .mode()
            & 0o7777,
        0o600
    );
}

#[test]
fn unsafe_sidecar_permissions_and_journal_symlinks_are_rejected_without_changing_mode() {
    use std::os::unix::fs::symlink;

    let permissions = PrivateProfile::new();
    let sidecar = outbox_path(&permissions.database);
    fs::write(&sidecar, b"synthetic outbox file").expect("create sidecar with default mode");
    fs::set_permissions(&sidecar, fs::Permissions::from_mode(0o640))
        .expect("set an unsafe sidecar mode");
    let original_mode = fs::metadata(&sidecar)
        .expect("read unsafe sidecar mode")
        .permissions()
        .mode()
        & 0o7777;
    assert_eq!(original_mode, 0o640);
    assert!(matches!(
        Storage::open_with_outbox(&permissions.database),
        Err(StorageError::OutboxUnsafePath)
    ));
    assert_eq!(
        fs::metadata(&sidecar)
            .expect("read sidecar mode after rejection")
            .permissions()
            .mode()
            & 0o7777,
        original_mode
    );

    let journal = PrivateProfile::new();
    let target = journal.directory.join("safe-target");
    fs::write(&target, b"preserve journal target").expect("create journal target");
    let journal_path = outbox_path(&journal.database).with_file_name(format!(
        "{}-journal",
        outbox_path(&journal.database)
            .file_name()
            .expect("outbox filename")
            .to_string_lossy()
    ));
    symlink(&target, &journal_path).expect("create rollback journal symlink");
    assert!(matches!(
        Storage::open_with_outbox(&journal.database),
        Err(StorageError::OutboxUnsafePath)
    ));
    assert_eq!(
        fs::read(target).expect("read preserved journal target"),
        b"preserve journal target"
    );
}

#[test]
fn paired_export_requires_no_pending_or_uncertain_admission() {
    let profile = PrivateProfile::new();
    let (mut storage, mut outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    assert!(
        storage
            .export_snapshot_with_outbox(&outbox)
            .expect("export idle paired snapshot")
            .starts_with(b"{")
    );

    let scope = reading_scope("node-a", "account-a", "profile-a");
    outbox
        .admit(&scope, "pending-article", ReadingStatus::Saved, 100)
        .expect("queue pending state");
    assert!(matches!(
        storage.export_snapshot_with_outbox(&outbox),
        Err(StorageError::OutboxPendingExport)
    ));
    let complete_backup = storage
        .export_pair_backup(&mut outbox)
        .expect("complete pair backup preserves pending state");
    assert_eq!(complete_backup.manifest.origin_id, outbox.origin_id());

    outbox
        .connection
        .commit_hook(Some(|| true))
        .expect("inject an uncertain commit result");
    let admission = outbox
        .admit(&scope, "uncertain-article", ReadingStatus::Saved, 100)
        .expect("record uncertain admission result");
    assert!(matches!(admission, OutboxAdmission::Unknown(_)));
    assert!(matches!(
        storage.export_snapshot_with_outbox(&outbox),
        Err(StorageError::OutboxPendingExport)
    ));
    assert!(matches!(
        storage.export_pair_backup(&mut outbox),
        Err(StorageError::OutboxPendingExport)
    ));
}

#[test]
fn named_acl_grant_is_rejected() {
    use exacl::{AclEntry, Perm, getfacl, setfacl};

    let profile = PrivateProfile::new();
    let (_storage, _outbox) =
        Storage::open_with_outbox(&profile.database).expect("open paired storage");
    let path = outbox_path(&profile.database);
    let mut entries = getfacl(&path, None).expect("read current outbox ACL");
    entries.push(AclEntry::allow_user("nobody", Perm::READ, None));
    setfacl(&[&path], &entries, None).expect("grant a synthetic other-user ACL entry");

    assert!(matches!(
        Storage::open_with_outbox(&profile.database),
        Err(StorageError::OutboxUnsafePath | StorageError::OutboxAclCheckFailed)
    ));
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

fn reading_scope(node: &str, account: &str, profile: &str) -> StorageScope {
    StorageScope::new(node, "v1", account, profile, "reading").expect("reading scope is valid")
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
            "siftivra-outbox-acceptance-{}-{timestamp}-{sequence}",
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
        let _ = fs::remove_file(self.database.with_extension("sqlite-journal"));
        let _ = fs::remove_file(outbox_path(&self.database).with_extension("sqlite-journal"));
        let _ = fs::remove_dir(&self.directory);
    }
}
