//! Recovery into a new private profile with a verified backup or JSON v2.

use super::*;
use rusqlite::{Connection, OpenFlags};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum PairRecoveryChoice {
    RestoreCompletePair(ReadingPairBackup),
    StartNewPairFromJsonV2(Vec<u8>),
    #[default]
    Cancel,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PairRecoveryOutcome {
    Cancelled,
    RestoredCompletePair {
        origin_id: uuid::Uuid,
        pairing_epoch: i64,
        quarantined_files: Vec<PathBuf>,
    },
    StartedNewPair {
        origin_id: uuid::Uuid,
        pairing_epoch: i64,
        quarantined_files: Vec<PathBuf>,
    },
}

impl Storage {
    /// Applies an explicit recovery choice to a new profile path.
    ///
    /// The default choice is Cancel. It returns before inspecting or changing
    /// the destination, so the existing profile remains byte-for-byte intact.
    pub fn recover_reading_pair_to_new_profile(
        choice: PairRecoveryChoice,
        destination: impl AsRef<Path>,
    ) -> Result<PairRecoveryOutcome, StorageError> {
        match choice {
            PairRecoveryChoice::Cancel => Ok(PairRecoveryOutcome::Cancelled),
            PairRecoveryChoice::RestoreCompletePair(backup) => {
                let quarantined_files = restore_pair_backup(&backup, destination.as_ref())?;
                Ok(PairRecoveryOutcome::RestoredCompletePair {
                    origin_id: backup.manifest.origin_id,
                    pairing_epoch: backup.manifest.pairing_epoch,
                    quarantined_files,
                })
            }
            PairRecoveryChoice::StartNewPairFromJsonV2(snapshot) => {
                let backup = build_new_pair_from_json_v2(&snapshot, destination.as_ref())?;
                let quarantined_files = restore_pair_backup(&backup, destination.as_ref())?;
                Ok(PairRecoveryOutcome::StartedNewPair {
                    origin_id: backup.manifest.origin_id,
                    pairing_epoch: backup.manifest.pairing_epoch,
                    quarantined_files,
                })
            }
        }
    }
}

fn restore_pair_backup(
    backup: &ReadingPairBackup,
    destination: &Path,
) -> Result<Vec<PathBuf>, StorageError> {
    restore_pair_backup_with_hook(backup, destination, || Ok(()))
}

pub(super) fn restore_pair_backup_with_hook(
    backup: &ReadingPairBackup,
    destination: &Path,
    after_quarantine: impl FnOnce() -> Result<(), StorageError>,
) -> Result<Vec<PathBuf>, StorageError> {
    backup.verify_manifest()?;
    let (target_main, target_outbox) = outbox::prepare_profile_paths(destination)?;
    let stage = StagedProfile::new(
        target_main.parent().ok_or(StorageError::OutboxUnsafePath)?,
        target_main
            .file_name()
            .ok_or(StorageError::OutboxUnsafePath)?,
    )?;
    write_private_file(&stage.main_path, &backup.main_database)?;
    write_private_file(&outbox_file_path(&stage.main_path), &backup.outbox_database)?;
    sync_directory(&stage.directory)?;
    verify_staged_pair(&stage.main_path, backup)?;

    let outbox_lock = if path_exists(&target_outbox)? {
        Some(outbox::lock_existing_for_restore(&target_outbox)?)
    } else {
        None
    };
    let main_lock = acquire_main_exclusive(&target_main)?;
    let quarantined_files = quarantine_profile_files(&target_main, &target_outbox)?;
    drop(outbox_lock);
    drop(main_lock);
    after_quarantine()?;
    install_staged_pair(&stage.main_path, &target_main)?;
    Ok(quarantined_files)
}

fn build_new_pair_from_json_v2(
    snapshot: &[u8],
    destination: &Path,
) -> Result<ReadingPairBackup, StorageError> {
    let version = serde_json::from_slice::<serde_json::Value>(snapshot)
        .ok()
        .and_then(|value| value.get("version").and_then(serde_json::Value::as_u64));
    if version != Some(2) {
        return Err(StorageError::OutboxPairBackupInvalid);
    }
    let (target_main, _) = outbox::prepare_profile_paths(destination)?;
    let stage = StagedProfile::new(
        target_main.parent().ok_or(StorageError::OutboxUnsafePath)?,
        target_main
            .file_name()
            .ok_or(StorageError::OutboxUnsafePath)?,
    )?;
    {
        let mut storage = Storage::open(&stage.main_path)?;
        storage.import_snapshot(snapshot)?;
    }
    let backup = {
        let (mut storage, mut outbox) = Storage::open_with_outbox(&stage.main_path)?;
        storage.export_pair_backup(&mut outbox)?
    };
    Ok(backup)
}

fn verify_staged_pair(path: &Path, backup: &ReadingPairBackup) -> Result<(), StorageError> {
    quick_check(path)?;
    quick_check(&outbox_file_path(path))?;
    let (storage, outbox) = Storage::open_with_outbox(path)?;
    if storage.schema_version()? != backup.manifest.main_schema_version
        || outbox.origin_id() != backup.manifest.origin_id
        || outbox.pairing_epoch() != backup.manifest.pairing_epoch
    {
        return Err(StorageError::OutboxPairBackupInvalid);
    }
    outbox.pending()?;
    drop(outbox);
    drop(storage);
    if fs::read(path)? != backup.main_database
        || fs::read(outbox_file_path(path))? != backup.outbox_database
    {
        return Err(StorageError::MigrationVerificationFailed);
    }
    Ok(())
}

fn install_staged_pair(stage_main: &Path, target_main: &Path) -> Result<(), StorageError> {
    let stage_outbox = outbox_file_path(stage_main);
    let target_outbox = outbox_file_path(target_main);
    let mut installed = Vec::new();
    let links = [
        (stage_outbox.as_path(), target_outbox.as_path()),
        (stage_main, target_main),
    ];
    for (source, destination) in links {
        if let Err(error) = fs::hard_link(source, destination) {
            remove_installed_links(&installed);
            return Err(StorageError::Io(error));
        }
        installed.push((source.to_path_buf(), destination.to_path_buf()));
    }
    let parent = target_main.parent().ok_or(StorageError::OutboxUnsafePath)?;
    if let Err(error) = sync_directory(parent) {
        remove_installed_links(&installed);
        return Err(error);
    }
    Ok(())
}

fn acquire_main_exclusive(path: &Path) -> Result<Option<Connection>, StorageError> {
    if !path_exists(path)? {
        return Ok(None);
    }
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    connection.busy_timeout(std::time::Duration::ZERO)?;
    match connection.execute_batch("BEGIN EXCLUSIVE;") {
        Ok(()) => Ok(Some(connection)),
        Err(rusqlite::Error::SqliteFailure(failure, _))
            if matches!(
                failure.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            Err(StorageError::OutboxBusy)
        }
        Err(rusqlite::Error::SqliteFailure(failure, _))
            if matches!(
                failure.code,
                rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
            ) =>
        {
            Ok(None)
        }
        Err(error) => Err(StorageError::Sqlite(error)),
    }
}

fn remove_installed_links(installed: &[(PathBuf, PathBuf)]) {
    for (source, destination) in installed.iter().rev() {
        if same_file(source, destination) {
            let _ = fs::remove_file(destination);
        }
    }
}

fn same_file(first: &Path, second: &Path) -> bool {
    let Ok(first_metadata) = fs::symlink_metadata(first) else {
        return false;
    };
    let Ok(second_metadata) = fs::symlink_metadata(second) else {
        return false;
    };
    first_metadata.dev() == second_metadata.dev() && first_metadata.ino() == second_metadata.ino()
}

fn quarantine_profile_files(main: &Path, sidecar: &Path) -> Result<Vec<PathBuf>, StorageError> {
    let mut sources = Vec::new();
    for (path, private) in sidecar_file_set(main, sidecar) {
        if path_exists(&path)? {
            if private {
                outbox::validate_private_file(&path)?;
            } else {
                validate_regular_file(&path)?;
            }
            sources.push(path);
        }
    }
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let parent = sidecar.parent().ok_or(StorageError::OutboxUnsafePath)?;
    let id = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let quarantine_token = format!(".quarantined-{}-{id}", std::process::id());
    let destinations = sources
        .iter()
        .map(|source| {
            let mut name = source
                .file_name()
                .ok_or(StorageError::OutboxUnsafePath)?
                .to_owned();
            name.push(&quarantine_token);
            let path = parent.join(name);
            if path_exists(&path)? {
                return Err(StorageError::DestinationExists);
            }
            Ok(path)
        })
        .collect::<Result<Vec<_>, StorageError>>()?;

    let mut linked = Vec::new();
    for (source, destination) in sources.iter().zip(&destinations) {
        if let Err(error) = fs::hard_link(source, destination) {
            for path in linked.iter().rev() {
                let _ = fs::remove_file(path);
            }
            return Err(StorageError::Io(error));
        }
        linked.push(destination.clone());
    }
    sync_directory(parent)?;
    for source in &sources {
        if let Err(error) = fs::remove_file(source) {
            return Err(StorageError::Io(error));
        }
    }
    sync_directory(parent)?;
    Ok(destinations)
}

fn sidecar_file_set(main: &Path, sidecar: &Path) -> Vec<(PathBuf, bool)> {
    ["", "-journal", "-wal", "-shm"]
        .into_iter()
        .map(|suffix| (append_suffix(main, suffix), false))
        .chain(
            ["", "-journal", "-wal", "-shm"]
                .into_iter()
                .map(|suffix| (append_suffix(sidecar, suffix), true)),
        )
        .collect()
}

fn validate_regular_file(path: &Path) -> Result<(), StorageError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| StorageError::OutboxUnsafePath)?;
    if metadata.file_type().is_symlink() || !metadata.file_type().is_file() {
        return Err(StorageError::OutboxUnsafePath);
    }
    Ok(())
}

fn quick_check(path: &Path) -> Result<(), StorageError> {
    let connection = rusqlite::Connection::open_with_flags(
        path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX
            | rusqlite::OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    let mut statement = connection.prepare("PRAGMA quick_check")?;
    let mut rows = statement.query([])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let result: String = row.get(0)?;
        if result != "ok" {
            return Err(StorageError::OutboxPairBackupInvalid);
        }
        count += 1;
    }
    if count != 1 {
        return Err(StorageError::OutboxPairBackupInvalid);
    }
    Ok(())
}

fn outbox_file_path(main: &Path) -> PathBuf {
    append_suffix(main, ".reading-outbox.sqlite")
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut value = path.as_os_str().to_os_string();
    value.push(suffix);
    PathBuf::from(value)
}

fn path_exists(path: &Path) -> Result<bool, StorageError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(StorageError::Io(error)),
    }
}

fn write_private_file(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    Ok(())
}

fn sync_directory(path: &Path) -> Result<(), StorageError> {
    File::open(path)?.sync_all()?;
    Ok(())
}

struct StagedProfile {
    directory: PathBuf,
    main_path: PathBuf,
}

impl StagedProfile {
    fn new(parent: &Path, main_name: &std::ffi::OsStr) -> Result<Self, StorageError> {
        loop {
            let id = STAGING_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let directory =
                parent.join(format!(".siftivra-pair-stage-{}-{id}", std::process::id()));
            match fs::DirBuilder::new().mode(0o700).create(&directory) {
                Ok(()) => {
                    return Ok(Self {
                        main_path: directory.join(main_name),
                        directory,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(StorageError::Io(error)),
            }
        }
    }
}

impl Drop for StagedProfile {
    fn drop(&mut self) {
        for (path, _) in sidecar_file_set(&self.main_path, &outbox_file_path(&self.main_path)) {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(&self.directory);
    }
}
