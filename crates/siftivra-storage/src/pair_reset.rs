//! Paired clear-all operation with a durable recovery copy.

use super::*;
use rusqlite::{Transaction, TransactionBehavior, params};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static RESET_BACKUP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

impl Storage {
    /// Clears reading state and advances both halves of the pairing together.
    ///
    /// A single-file recovery archive is synced before either database changes.
    /// If either commit or later verification fails, the error includes that
    /// archive path so the previous pair remains recoverable.
    pub fn clear_all_reading_states_with_outbox(
        &mut self,
        outbox: &mut ReadingOutbox,
    ) -> Result<i64, StorageError> {
        if !outbox.unresolved_unknown_operations.is_empty() {
            return Err(StorageError::OutboxPendingExport);
        }
        let current = self.read_pairing()?;
        if current.is_none() || current != outbox.read_pairing()? {
            return Err(StorageError::OutboxPairMismatch);
        }
        let new_epoch = outbox
            .pairing_epoch()
            .checked_add(1)
            .ok_or(StorageError::OutboxPairMismatch)?;
        let backup = self.export_pair_backup(outbox)?;
        let parent = outbox.path.parent().ok_or(StorageError::OutboxUnsafePath)?;
        let backup_path = persist_recovery_archive(&backup, parent)?;

        if clear_pair_transactions(self, outbox, new_epoch).is_err() {
            return Err(StorageError::OutboxPairResetFailed { backup_path });
        }
        let verification = (|| {
            if self.read_pairing()? != outbox.read_pairing()? {
                return Err(StorageError::OutboxPairMismatch);
            }
            if outbox.pairing_epoch() + 1 != new_epoch
                || !outbox.pending()?.is_empty()
                || !outbox.is_empty()?
            {
                return Err(StorageError::OutboxInvalidOperation);
            }
            outbox.reset_pairing_epoch_after_clear(new_epoch)
        })();
        if verification.is_err() {
            return Err(StorageError::OutboxPairResetFailed { backup_path });
        }
        remove_recovery_archive(&backup_path)
            .map_err(|_| StorageError::OutboxPairResetFailed { backup_path })?;
        Ok(new_epoch)
    }
}

fn clear_pair_transactions(
    storage: &Storage,
    outbox: &ReadingOutbox,
    new_epoch: i64,
) -> Result<(), StorageError> {
    storage
        .read_pairing()?
        .ok_or(StorageError::OutboxPairMismatch)?;
    let main_transaction =
        Transaction::new_unchecked(&storage.connection, TransactionBehavior::Exclusive)?;
    let outbox_transaction =
        Transaction::new_unchecked(&outbox.connection, TransactionBehavior::Exclusive)?;
    main_transaction.execute("DELETE FROM reading_state", [])?;
    main_transaction.execute("DELETE FROM reading_state_revision", [])?;
    main_transaction.execute("DELETE FROM reading_operation_receipt", [])?;
    let updated_main = main_transaction.execute(
        "UPDATE reading_pairing SET pairing_epoch = ?1 WHERE singleton = 1 AND origin_id = ?2 AND pairing_epoch = ?3",
        params![new_epoch, outbox.origin_id().to_string(), outbox.pairing_epoch()],
    )?;
    if updated_main != 1 {
        return Err(StorageError::OutboxPairMismatch);
    }

    outbox_transaction.execute("DELETE FROM outbox_pending", [])?;
    outbox_transaction.execute("DELETE FROM outbox_revision", [])?;
    let updated_outbox = outbox_transaction.execute(
        "UPDATE outbox_pairing SET pairing_epoch = ?1 WHERE singleton = 1 AND origin_id = ?2 AND pairing_epoch = ?3",
        params![new_epoch, outbox.origin_id().to_string(), outbox.pairing_epoch()],
    )?;
    if updated_outbox != 1 {
        return Err(StorageError::OutboxPairMismatch);
    }
    outbox::check_transaction_budget(&outbox_transaction, &outbox.path)?;

    main_transaction.commit()?;
    outbox_transaction.commit()?;
    Ok(())
}

fn persist_recovery_archive(
    backup: &ReadingPairBackup,
    parent: &Path,
) -> Result<PathBuf, StorageError> {
    let archive = backup.archive_bytes()?;
    let file_name = loop {
        let id = RESET_BACKUP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let candidate = parent.join(format!(
            ".siftivra-pair-reset-{}-{id}.backup",
            std::process::id()
        ));
        if !candidate.exists() {
            break candidate;
        }
    };
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file_name)?;
    if let Err(error) = file.write_all(&archive).and_then(|()| file.sync_all()) {
        let _ = fs::remove_file(&file_name);
        return Err(StorageError::Io(error));
    }
    if File::open(parent)
        .and_then(|directory| directory.sync_all())
        .is_err()
    {
        return Err(StorageError::OutboxPairResetFailed {
            backup_path: file_name,
        });
    }
    Ok(file_name)
}

fn remove_recovery_archive(path: &Path) -> Result<(), StorageError> {
    fs::remove_file(path)?;
    let parent = path.parent().ok_or(StorageError::OutboxUnsafePath)?;
    File::open(parent)?.sync_all()?;
    Ok(())
}
