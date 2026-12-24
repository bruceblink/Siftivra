//! Bounded desktop reading-state storage with durable Outbox admission.

use std::path::Path;

use siftivra_core::reading::{ReadingScope, ReadingStatus};
#[cfg(test)]
use siftivra_storage::StorageKey;
use siftivra_storage::{
    OutboxAdmission, ReadingAcknowledgeOutcome, ReadingApplyOutcome, ReadingOutbox,
    ReadingOutboxOperation, Storage, StorageError, StorageScope,
};

#[path = "reading_persistence_helpers.rs"]
mod helpers;
use helpers::{
    apply_with_unknown_retry, format_storage_error, from_storage_status, main_store_missing,
    main_store_unavailable, outbox_pending_for_profile, overlay_profile_pending,
    overlay_scope_pending, pending_item, pending_status, resolve_unknown_ack,
    storage_scope_for_reading_scope, to_storage_status, write_result,
};

/// One pending Outbox target that can be shown without claiming main-store application.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReadingOutboxPending {
    pub(crate) scope: ReadingScope,
    pub(crate) article_key: String,
    pub(crate) status: ReadingStatus,
    pub(crate) operation_id: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReadingHydration {
    pub(crate) records: Vec<(ReadingScope, String, ReadingStatus)>,
    pub(crate) pending: Vec<ReadingOutboxPending>,
    pub(crate) pair_verified: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReadingWriteState {
    Applied,
    Pending,
    Unknown(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReadingWriteResult {
    pub(crate) operation_id: String,
    pub(crate) scope: ReadingScope,
    pub(crate) article_key: String,
    pub(crate) status: ReadingStatus,
    pub(crate) state: ReadingWriteState,
}

pub(crate) enum ReadingAdmission {
    DurablyQueued(ReadingOutboxOperation),
    AlreadyAcknowledged(ReadingOutboxOperation),
    Unknown(ReadingOutboxOperation, String),
}

pub(crate) fn outbox_pending_item(operation: &ReadingOutboxOperation) -> ReadingOutboxPending {
    pending_item(operation)
}

/// A bounded storage boundary for one desktop reading profile.
pub struct ReadingPersistence {
    storage: Option<Storage>,
    outbox: Option<ReadingOutbox>,
    scope: StorageScope,
    pair_verified: bool,
    main_store_error: Option<String>,
}

impl ReadingPersistence {
    /// Opens a plain SQLite adapter for storage tests and legacy callers.
    pub fn open(path: impl AsRef<Path>, scope: StorageScope) -> Result<Self, StorageError> {
        Ok(Self {
            storage: Some(Storage::open(path)?),
            outbox: None,
            scope,
            pair_verified: false,
            main_store_error: None,
        })
    }

    /// Opens or bootstraps the paired profile. Existing Outbox data remains available when the
    /// main database cannot open. The caller can then accept durable operations and retry the
    /// main-store attachment later.
    pub(crate) fn open_for_profile(
        path: impl AsRef<Path>,
        reading_scope: &ReadingScope,
    ) -> Result<Self, StorageError> {
        let storage_scope = storage_scope_for_reading_scope(reading_scope)?;
        let path = path.as_ref();
        match ReadingOutbox::open_for_profile(path) {
            Ok(outbox) => Self::attach_existing_outbox(path, storage_scope, outbox),
            Err(StorageError::OutboxPairMismatch) => {
                let (storage, outbox) = Storage::open_with_outbox(path)?;
                Ok(Self {
                    storage: Some(storage),
                    outbox: Some(outbox),
                    scope: storage_scope,
                    pair_verified: true,
                    main_store_error: None,
                })
            }
            Err(error) => Err(error),
        }
    }

    fn attach_existing_outbox(
        path: &Path,
        scope: StorageScope,
        outbox: ReadingOutbox,
    ) -> Result<Self, StorageError> {
        match Storage::open_paired_with_outbox(path, &outbox) {
            Ok(storage) => Ok(Self {
                storage: Some(storage),
                outbox: Some(outbox),
                scope,
                pair_verified: true,
                main_store_error: None,
            }),
            Err(StorageError::OutboxPairMismatch) if main_store_missing(path) => Ok(Self {
                storage: None,
                outbox: Some(outbox),
                scope,
                pair_verified: false,
                main_store_error: Some("main database is missing".to_owned()),
            }),
            Err(StorageError::OutboxPairMismatch) => Err(StorageError::OutboxPairMismatch),
            Err(error) if main_store_unavailable(&error) => Ok(Self {
                storage: None,
                outbox: Some(outbox),
                scope,
                pair_verified: false,
                main_store_error: Some(format_storage_error(error)),
            }),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn main_store_ready(&self) -> bool {
        self.storage.is_some() && self.pair_verified
    }

    pub(crate) fn main_store_error(&self) -> Option<&str> {
        self.main_store_error.as_deref()
    }

    /// Attempts to attach the existing main database to this Outbox without replacing either file.
    pub(crate) fn retry_main_store(&mut self, path: &Path) -> Result<bool, StorageError> {
        if self.main_store_ready() {
            return Ok(true);
        }
        let outbox = self
            .outbox
            .as_ref()
            .ok_or(StorageError::OutboxPairMismatch)?;
        match Storage::open_paired_with_outbox(path, outbox) {
            Ok(storage) => {
                self.storage = Some(storage);
                self.pair_verified = true;
                self.main_store_error = None;
                Ok(true)
            }
            Err(StorageError::OutboxPairMismatch) if main_store_missing(path) => {
                self.main_store_error = Some("main database is missing".to_owned());
                Ok(false)
            }
            Err(StorageError::OutboxPairMismatch) => Err(StorageError::OutboxPairMismatch),
            Err(error) if main_store_unavailable(&error) => {
                self.main_store_error = Some(format_storage_error(error));
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }

    #[cfg(test)]
    pub(crate) fn open_encrypted(
        path: impl AsRef<Path>,
        scope: StorageScope,
        key: &StorageKey,
    ) -> Result<Self, StorageError> {
        Ok(Self {
            storage: Some(Storage::open_encrypted(path, key)?),
            outbox: None,
            scope,
            pair_verified: false,
            main_store_error: None,
        })
    }

    pub fn status(&self, article_key: &str) -> Result<ReadingStatus, StorageError> {
        let Some(storage) = self.storage.as_ref() else {
            return Ok(ReadingStatus::Unread);
        };
        let stored = storage
            .get_reading_state(&self.scope, article_key)
            .map(from_storage_status)?;
        if !self.main_store_ready() {
            return Ok(stored);
        }
        let Some(outbox) = self.outbox.as_ref().filter(|_| self.pair_verified) else {
            return Ok(stored);
        };
        Ok(pending_status(outbox, storage, &self.scope, article_key)?.unwrap_or(stored))
    }

    /// Returns persisted rows with verified pending operations overlaid.
    pub fn hydrate(&self) -> Result<Vec<(String, ReadingStatus)>, StorageError> {
        let Some(storage) = self.storage.as_ref() else {
            return Ok(Vec::new());
        };
        let records = storage
            .list_reading_states(&self.scope)?
            .into_iter()
            .map(|record| (record.article_key, from_storage_status(record.status)))
            .collect::<Vec<_>>();
        if !self.main_store_ready() {
            return Ok(records);
        }
        overlay_scope_pending(records, &self.scope, self.outbox.as_ref(), storage)
    }

    /// Reads one node scope using the same paired store as the writer.
    pub(crate) fn hydrate_for_scope(
        &self,
        scope: &ReadingScope,
    ) -> Result<Vec<(String, ReadingStatus)>, StorageError> {
        let scope = storage_scope_for_reading_scope(scope)?;
        if scope.account_scope() != self.scope.account_scope()
            || scope.profile() != self.scope.profile()
        {
            return Err(StorageError::InvalidScope);
        }
        let storage = self
            .storage
            .as_ref()
            .filter(|_| self.main_store_ready())
            .ok_or(StorageError::OutboxPairMismatch)?;
        let records = storage
            .list_reading_states(&scope)?
            .into_iter()
            .map(|record| (record.article_key, from_storage_status(record.status)))
            .collect();
        overlay_scope_pending(records, &scope, self.outbox.as_ref(), storage)
    }

    pub(crate) fn hydrate_with_pending(
        &self,
        profile: &ReadingScope,
    ) -> Result<ReadingHydration, StorageError> {
        let storage_scope = storage_scope_for_reading_scope(profile)?;
        let mut records = match self.storage.as_ref() {
            Some(storage) => storage
                .list_reading_states_for_profile(&storage_scope)?
                .into_iter()
                .map(|(node_scope, record)| {
                    (
                        ReadingScope::new(node_scope, profile.account_scope(), profile.profile())
                            .expect("storage returned a validated reading node scope"),
                        record.article_key,
                        from_storage_status(record.status),
                    )
                })
                .collect::<Vec<_>>(),
            None => Vec::new(),
        };
        let pending = outbox_pending_for_profile(self.outbox.as_ref(), profile)?;
        if let Some(storage) = self.storage.as_ref().filter(|_| self.main_store_ready()) {
            records = overlay_profile_pending(records, profile, self.outbox.as_ref(), storage)?;
        }
        Ok(ReadingHydration {
            records,
            pending,
            pair_verified: self.main_store_ready(),
        })
    }

    /// Reads the complete profile after the paired main store is reattached.
    pub(crate) fn hydrate_attached_profile(&self) -> Result<ReadingHydration, StorageError> {
        let profile = ReadingScope::new(
            self.scope.node_scope(),
            self.scope.account_scope(),
            self.scope.profile(),
        )
        .ok_or(StorageError::InvalidScope)?;
        self.hydrate_with_pending(&profile)
    }

    /// Keeps the old unpaired method available for storage tests. Worker callers use the
    /// outcome-bearing paired method below.
    pub fn set(
        &mut self,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        match (self.storage.as_mut(), self.outbox.as_mut()) {
            (Some(storage), None) => storage.set_reading_state(
                &self.scope,
                article_key,
                to_storage_status(status),
                updated_at_ms,
            ),
            _ => self
                .set_for_scope_with_outcome(
                    &ReadingScope::new(
                        self.scope.node_scope(),
                        self.scope.account_scope(),
                        self.scope.profile(),
                    )
                    .expect("validated storage scope remains valid"),
                    article_key,
                    status,
                    updated_at_ms,
                )
                .map(|_| ()),
        }
    }

    #[cfg(test)]
    pub(crate) fn set_for_scope(
        &mut self,
        scope: &ReadingScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        self.set_for_scope_with_outcome(scope, article_key, status, updated_at_ms)
            .map(|_| ())
    }

    pub(crate) fn set_for_scope_with_outcome(
        &mut self,
        scope: &ReadingScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<ReadingWriteResult, StorageError> {
        match self.admit_for_scope(scope, article_key, status, updated_at_ms)? {
            ReadingAdmission::DurablyQueued(operation) => self.apply_admitted(operation),
            ReadingAdmission::AlreadyAcknowledged(operation) => {
                Ok(write_result(&operation, ReadingWriteState::Applied))
            }
            ReadingAdmission::Unknown(operation, error) => {
                Ok(write_result(&operation, ReadingWriteState::Unknown(error)))
            }
        }
    }

    pub(crate) fn admit_for_scope(
        &mut self,
        scope: &ReadingScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<ReadingAdmission, StorageError> {
        let storage_scope = storage_scope_for_reading_scope(scope)?;
        if storage_scope.account_scope() != self.scope.account_scope()
            || storage_scope.profile() != self.scope.profile()
        {
            return Err(StorageError::InvalidScope);
        }
        let outbox = self
            .outbox
            .as_mut()
            .ok_or(StorageError::PairedReadingMutationRequiresOutbox)?;
        match outbox.admit(
            &storage_scope,
            article_key,
            to_storage_status(status),
            updated_at_ms,
        )? {
            OutboxAdmission::DurablyQueued(operation) => {
                Ok(ReadingAdmission::DurablyQueued(operation))
            }
            OutboxAdmission::AlreadyAcknowledged(operation) => {
                Ok(ReadingAdmission::AlreadyAcknowledged(operation))
            }
            OutboxAdmission::Unknown(operation) => match outbox.retry_unknown(&operation) {
                Ok(OutboxAdmission::DurablyQueued(operation)) => {
                    Ok(ReadingAdmission::DurablyQueued(operation))
                }
                Ok(OutboxAdmission::AlreadyAcknowledged(operation)) => {
                    Ok(ReadingAdmission::AlreadyAcknowledged(operation))
                }
                Ok(OutboxAdmission::Unknown(operation)) => Ok(ReadingAdmission::Unknown(
                    operation,
                    "Outbox admission remains uncertain".into(),
                )),
                Err(error) => Ok(ReadingAdmission::Unknown(
                    operation,
                    format_storage_error(error),
                )),
            },
        }
    }

    pub(crate) fn apply_admitted(
        &mut self,
        operation: ReadingOutboxOperation,
    ) -> Result<ReadingWriteResult, StorageError> {
        self.apply_and_ack(operation)
    }

    pub(crate) fn retry_unknown_admission(
        &mut self,
        operation: &ReadingOutboxOperation,
    ) -> ReadingAdmission {
        let Some(outbox) = self.outbox.as_mut() else {
            return ReadingAdmission::Unknown(
                operation.clone(),
                "Outbox is unavailable for unknown-operation recovery".to_owned(),
            );
        };
        match outbox.retry_unknown(operation) {
            Ok(OutboxAdmission::DurablyQueued(operation)) => {
                ReadingAdmission::DurablyQueued(operation)
            }
            Ok(OutboxAdmission::AlreadyAcknowledged(operation)) => {
                ReadingAdmission::AlreadyAcknowledged(operation)
            }
            Ok(OutboxAdmission::Unknown(operation)) => ReadingAdmission::Unknown(
                operation,
                "Outbox admission remains uncertain".to_owned(),
            ),
            Err(error) => ReadingAdmission::Unknown(operation.clone(), format_storage_error(error)),
        }
    }

    pub(crate) fn replay_pending_operations(
        &mut self,
    ) -> Result<Vec<(ReadingOutboxOperation, ReadingWriteResult)>, StorageError> {
        let Some(outbox) = self.outbox.as_ref() else {
            return Ok(Vec::new());
        };
        let pending = outbox.pending()?;
        pending
            .into_iter()
            .map(|operation| {
                let result = self.apply_and_ack(operation.clone())?;
                Ok((operation, result))
            })
            .collect()
    }

    fn apply_and_ack(
        &mut self,
        operation: ReadingOutboxOperation,
    ) -> Result<ReadingWriteResult, StorageError> {
        let Some(mut storage) = self.storage.take() else {
            return Ok(write_result(&operation, ReadingWriteState::Pending));
        };
        match apply_with_unknown_retry(&mut storage, &operation) {
            Ok(ReadingApplyOutcome::Applied | ReadingApplyOutcome::AlreadyApplied) => {}
            Ok(ReadingApplyOutcome::Unknown) => {
                self.storage = Some(storage);
                return Ok(write_result(
                    &operation,
                    ReadingWriteState::Unknown("main-store commit is uncertain".into()),
                ));
            }
            Ok(ReadingApplyOutcome::Superseded) => {
                self.storage = Some(storage);
                return Ok(write_result(
                    &operation,
                    ReadingWriteState::Unknown("main store has a newer revision".into()),
                ));
            }
            Err(error) if main_store_unavailable(&error) => {
                self.main_store_error = Some(format_storage_error(error));
                self.pair_verified = false;
                return Ok(write_result(&operation, ReadingWriteState::Pending));
            }
            Err(error) => {
                self.storage = Some(storage);
                return Err(error);
            }
        }
        let Some(outbox) = self.outbox.as_mut() else {
            self.storage = Some(storage);
            return Err(StorageError::OutboxPairMismatch);
        };
        let result = match storage.acknowledge_outbox_operation(outbox, &operation) {
            Ok(ReadingAcknowledgeOutcome::Acknowledged) => {
                Ok(write_result(&operation, ReadingWriteState::Applied))
            }
            Ok(ReadingAcknowledgeOutcome::NotAcknowledged) => {
                Ok(write_result(&operation, ReadingWriteState::Pending))
            }
            Ok(ReadingAcknowledgeOutcome::Unknown) => {
                resolve_unknown_ack(outbox, &mut storage, operation.clone())
            }
            Err(error) => Err(error),
        };
        match result {
            Err(error) if main_store_unavailable(&error) => {
                self.main_store_error = Some(format_storage_error(error));
                self.pair_verified = false;
                Ok(write_result(&operation, ReadingWriteState::Pending))
            }
            Err(error) => {
                self.storage = Some(storage);
                Err(error)
            }
            Ok(result) => {
                self.storage = Some(storage);
                Ok(result)
            }
        }
    }

    pub fn export_snapshot(&self) -> Result<Vec<u8>, StorageError> {
        let storage = self
            .storage
            .as_ref()
            .ok_or(StorageError::OutboxPendingExport)?;
        match self.outbox.as_ref() {
            Some(outbox) => storage.export_snapshot_with_outbox(outbox),
            None => storage.export_snapshot(),
        }
    }

    pub fn import_snapshot(&mut self, bytes: &[u8]) -> Result<(), StorageError> {
        let storage = self
            .storage
            .as_mut()
            .ok_or(StorageError::OutboxPendingExport)?;
        storage.import_snapshot(bytes)
    }
}
