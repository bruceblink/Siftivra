//! Explicit SQLite adapter for desktop reading state.
//!
//! The adapter is not opened by the default Rune state. A later application
//! integration can construct it from an explicit path on a worker thread.

use std::path::Path;

use siftivra_core::reading::{ReadingScope, ReadingStatus};
#[cfg(test)]
use siftivra_storage::StorageKey;
use siftivra_storage::{
    ReadingStatus as StorageReadingStatus, Storage, StorageError, StorageScope,
};

const STORAGE_API_SCOPE: &str = "v1";
const READING_QUERY_SCOPE: &str = "reading";

/// A bounded storage boundary for one desktop reading scope.
pub struct ReadingPersistence {
    storage: Storage,
    scope: StorageScope,
}

impl ReadingPersistence {
    /// Opens the explicit database path without changing the default offline
    /// desktop startup path.
    pub fn open(path: impl AsRef<Path>, scope: StorageScope) -> Result<Self, StorageError> {
        Ok(Self {
            storage: Storage::open(path)?,
            scope,
        })
    }

    pub(crate) fn open_for_profile(
        path: impl AsRef<Path>,
        reading_scope: &ReadingScope,
    ) -> Result<Self, StorageError> {
        Self::open(path, storage_scope_for_reading_scope(reading_scope)?)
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

    /// Returns the bounded reading rows for every known node in this profile.
    pub(crate) fn hydrate_all_nodes(
        &self,
        profile: &ReadingScope,
    ) -> Result<Vec<(ReadingScope, String, ReadingStatus)>, StorageError> {
        let profile_scope = storage_scope_for_reading_scope(profile)?;
        self.storage
            .list_reading_states_for_profile(&profile_scope)
            .map(|records| {
                records
                    .into_iter()
                    .map(|(node_scope, record)| {
                        (
                            ReadingScope::new(
                                node_scope,
                                profile.account_scope(),
                                profile.profile(),
                            )
                            .expect("storage returned a validated reading node scope"),
                            record.article_key,
                            from_storage_status(record.status),
                        )
                    })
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

    pub(crate) fn set_for_scope(
        &mut self,
        scope: &ReadingScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        let storage_scope = storage_scope_for_reading_scope(scope)?;
        self.storage.set_reading_state(
            &storage_scope,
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

fn storage_scope_for_reading_scope(
    reading_scope: &ReadingScope,
) -> Result<StorageScope, StorageError> {
    StorageScope::new(
        reading_scope.node_scope(),
        STORAGE_API_SCOPE,
        reading_scope.account_scope(),
        reading_scope.profile(),
        READING_QUERY_SCOPE,
    )
}
