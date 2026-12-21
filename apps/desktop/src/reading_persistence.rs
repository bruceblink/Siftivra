//! Explicit SQLite adapter for desktop reading state.
//!
//! The adapter is not opened by the default Rune state. A later application
//! integration can construct it from an explicit path on a worker thread.

use std::path::Path;

use siftivra_core::reading::ReadingStatus;
use siftivra_storage::{
    ReadingStatus as StorageReadingStatus, Storage, StorageError, StorageScope,
};
#[cfg(test)]
use siftivra_storage::StorageKey;

/// A bounded storage boundary for one desktop reading scope.
pub struct ReadingPersistence {
    storage: Storage,
    scope: StorageScope,
}

impl ReadingPersistence {
    /// Opens the explicit database path without changing the default offline
    /// desktop startup path.
    pub fn open(
        path: impl AsRef<Path>,
        scope: StorageScope,
    ) -> Result<Self, StorageError> {
        Ok(Self {
            storage: Storage::open(path)?,
            scope,
        })
    }

    #[cfg(test)]
    pub(crate) fn open_encrypted(
        path: impl AsRef<Path>,
        scope: StorageScope,
        key: &StorageKey,
    ) -> Result<Self, StorageError> {
        Ok(Self {
            storage: Storage::open_encrypted(path, key)?,
            scope,
        })
    }

    pub fn status(&self, article_key: &str) -> Result<ReadingStatus, StorageError> {
        self.storage
            .get_reading_state(&self.scope, article_key)
            .map(from_storage_status)
    }

    /// Returns the bounded persisted rows for this scope in stable key order.
    pub fn hydrate(&self) -> Result<Vec<(String, ReadingStatus)>, StorageError> {
        self.storage
            .list_reading_states(&self.scope)
            .map(|records| {
                records
                    .into_iter()
                    .map(|record| (record.article_key, from_storage_status(record.status)))
                    .collect()
            })
    }

    pub fn set(
        &mut self,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        self.storage.set_reading_state(
            &self.scope,
            article_key,
            to_storage_status(status),
            updated_at_ms,
        )
    }

    pub fn export_snapshot(&self) -> Result<Vec<u8>, StorageError> {
        self.storage.export_snapshot()
    }

    pub fn import_snapshot(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        self.storage.import_snapshot(bytes)
    }
}

fn to_storage_status(status: ReadingStatus) -> StorageReadingStatus {
    match status {
        ReadingStatus::Unread => StorageReadingStatus::Unread,
        ReadingStatus::Read => StorageReadingStatus::Read,
        ReadingStatus::Saved => StorageReadingStatus::Saved,
        ReadingStatus::Hidden => StorageReadingStatus::Hidden,
    }
}

fn from_storage_status(status: StorageReadingStatus) -> ReadingStatus {
    match status {
        StorageReadingStatus::Unread => ReadingStatus::Unread,
        StorageReadingStatus::Read => ReadingStatus::Read,
        StorageReadingStatus::Saved => ReadingStatus::Saved,
        StorageReadingStatus::Hidden => ReadingStatus::Hidden,
    }
}
