use super::*;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static MIGRATION_TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

impl Storage {
    /// Exports a SQLCipher database file, not a plaintext JSON envelope.
    ///
    /// The destination is created through a same-directory temporary file and
    /// is published through a same-directory no-replace link only after a
    /// close/reopen export check succeeds.
    /// An existing destination is never replaced.
    pub fn export_encrypted_to(
        &self,
        destination: impl AsRef<Path>,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let snapshot = self.export_snapshot()?;
        write_encrypted_snapshot(&snapshot, destination.as_ref(), key)
    }

    /// Restores a SQLCipher database file into a new destination.
    ///
    /// The source must be a closed, quiescent SQLCipher file. It is copied
    /// without opening or mutating it. The destination must not exist; the
    /// copied file is opened with the supplied key and verified after a
    /// close/reopen before it is atomically published into place. A failed
    /// restore leaves the source and destination unchanged.
    pub fn restore_encrypted_from(
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let source = source.as_ref();
        let destination = destination.as_ref();
        if path_exists(destination)? {
            return Err(StorageError::DestinationExists);
        }
        ensure_restore_source_quiescent(source)?;

        let temporary = create_migration_temp_file(destination)?;
        let result = (|| {
            fs::copy(source, &temporary)?;
            verify_encrypted_file(&temporary, key)?;
            install_migration_temp(&temporary, destination)?;
            Ok(())
        })();
        if result.is_err() {
            cleanup_migration_temp(&temporary);
        }
        result
    }

    /// Copies a plaintext database into a new encrypted database. The source
    /// is only read. The destination is created through a same-directory
    /// temporary file and is published through a same-directory no-replace
    /// link only after a close/reopen export check succeeds.
    pub fn migrate_plaintext_to_encrypted(
        source: impl AsRef<Path>,
        destination: impl AsRef<Path>,
        key: &StorageKey,
    ) -> Result<(), StorageError> {
        let source = source.as_ref();
        let destination = destination.as_ref();
        if path_exists(destination)? {
            return Err(StorageError::DestinationExists);
        }

        let snapshot = {
            let source_storage = Self::open(source)?;
            source_storage.export_snapshot()?
        };
        write_encrypted_snapshot(&snapshot, destination, key)
    }
}

fn path_exists(path: &Path) -> Result<bool, StorageError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(StorageError::Io(error)),
    }
}

fn create_migration_temp_file(destination: &Path) -> Result<PathBuf, StorageError> {
    let directory = destination
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let process = std::process::id();
    loop {
        let sequence = MIGRATION_TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let temporary = directory.join(format!(".siftivra-migration-{process}-{sequence}.sqlite"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => {
                drop(file);
                return Ok(temporary);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(StorageError::Io(error)),
        }
    }
}

fn cleanup_migration_temp(path: &Path) {
    let _ = fs::remove_file(path);
    for suffix in ["-wal", "-shm", "-journal"] {
        let _ = fs::remove_file(sqlite_sidecar_path(path, suffix));
    }
}

/// Publishes a verified migration file without replacing a destination that
/// appeared after the initial existence check. A hard link is created in the
/// same directory, so the destination entry becomes visible atomically and
/// `AlreadyExists` remains a safe failure. The temporary link is removed only
/// after the destination link succeeds. The hard link is the commit point;
/// temporary-link cleanup is best effort and cannot make a successful publish
/// fail or remove the destination.
pub(crate) fn install_migration_temp(
    temporary: &Path,
    destination: &Path,
) -> Result<(), StorageError> {
    fs::hard_link(temporary, destination)?;
    // The destination now references the verified inode. A cleanup failure
    // leaves a harmless same-directory duplicate that can be removed later;
    // returning an error here would falsely report a failed migration after
    // the destination was already committed.
    let _ = fs::remove_file(temporary);
    Ok(())
}

pub(crate) fn sqlite_sidecar_path(path: &Path, suffix: &str) -> PathBuf {
    let mut sidecar = path.as_os_str().to_os_string();
    sidecar.push(suffix);
    PathBuf::from(sidecar)
}

fn ensure_restore_source_quiescent(source: &Path) -> Result<(), StorageError> {
    // `fs::copy` follows symlinks. Rejecting them keeps the sidecar check
    // attached to the actual source file instead of an alias path that could
    // hide an active WAL, journal, or shared-memory file.
    let metadata = fs::symlink_metadata(source)?;
    if metadata.file_type().is_symlink() {
        return Err(StorageError::RestoreSourceNotQuiescent);
    }
    for suffix in ["-wal", "-shm", "-journal"] {
        if path_exists(&sqlite_sidecar_path(source, suffix))? {
            return Err(StorageError::RestoreSourceNotQuiescent);
        }
    }
    Ok(())
}

fn verify_encrypted_file(path: &Path, key: &StorageKey) -> Result<(), StorageError> {
    let snapshot = {
        let encrypted = Storage::open_encrypted(path, key)?;
        encrypted.export_snapshot()?
    };
    verify_encrypted_snapshot(path, key, &snapshot)
}

fn verify_encrypted_snapshot(
    path: &Path,
    key: &StorageKey,
    expected: &[u8],
) -> Result<(), StorageError> {
    let encrypted = Storage::open_encrypted(path, key)?;
    if encrypted.export_snapshot()? != expected {
        return Err(StorageError::MigrationVerificationFailed);
    }
    drop(encrypted);

    let reopened = Storage::open_encrypted(path, key)?;
    if reopened.export_snapshot()? != expected {
        return Err(StorageError::MigrationVerificationFailed);
    }
    Ok(())
}

fn write_encrypted_snapshot(
    snapshot: &[u8],
    destination: &Path,
    key: &StorageKey,
) -> Result<(), StorageError> {
    if path_exists(destination)? {
        return Err(StorageError::DestinationExists);
    }

    let temporary = create_migration_temp_file(destination)?;
    let result = (|| {
        {
            let mut encrypted = Storage::open_encrypted(&temporary, key)?;
            encrypted.import_snapshot(snapshot)?;
        }

        verify_encrypted_snapshot(&temporary, key, snapshot)?;
        install_migration_temp(&temporary, destination)?;
        Ok(())
    })();
    if result.is_err() {
        cleanup_migration_temp(&temporary);
    }
    result
}
