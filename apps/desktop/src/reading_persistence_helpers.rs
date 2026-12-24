use std::fs;
use std::path::Path;

use siftivra_core::reading::{ReadingScope, ReadingStatus};
use siftivra_storage::{
    OutboxAdmission, ReadingAcknowledgeOutcome, ReadingOutbox, ReadingOutboxOperation,
    ReadingStatus as StorageReadingStatus, Storage, StorageError, StorageScope,
};

use super::{ReadingOutboxPending, ReadingWriteResult, ReadingWriteState};

const STORAGE_API_SCOPE: &str = "v1";
const READING_QUERY_SCOPE: &str = "reading";

pub(super) fn write_result(
    operation: &ReadingOutboxOperation,
    state: ReadingWriteState,
) -> ReadingWriteResult {
    ReadingWriteResult {
        operation_id: operation.operation_id.to_string(),
        scope: ReadingScope::new(
            operation.scope.node_scope(),
            operation.scope.account_scope(),
            operation.scope.profile(),
        )
        .expect("Outbox operations use validated scopes"),
        article_key: operation.article_key.clone(),
        status: from_storage_status(operation.status),
        state,
    }
}

pub(super) fn outbox_pending_for_profile(
    outbox: Option<&ReadingOutbox>,
    profile: &ReadingScope,
) -> Result<Vec<ReadingOutboxPending>, StorageError> {
    let Some(outbox) = outbox else {
        return Ok(Vec::new());
    };
    outbox
        .pending()?
        .into_iter()
        .filter(|operation| {
            operation.scope.account_scope() == profile.account_scope()
                && operation.scope.profile() == profile.profile()
                && operation.scope.api_scope() == STORAGE_API_SCOPE
                && operation.scope.query_fingerprint() == READING_QUERY_SCOPE
        })
        .map(|operation| Ok(pending_item(&operation)))
        .collect()
}

pub(super) fn pending_item(operation: &ReadingOutboxOperation) -> ReadingOutboxPending {
    ReadingOutboxPending {
        scope: ReadingScope::new(
            operation.scope.node_scope(),
            operation.scope.account_scope(),
            operation.scope.profile(),
        )
        .expect("StorageScope contains validated reading node fields"),
        article_key: operation.article_key.clone(),
        status: from_storage_status(operation.status),
        operation_id: operation.operation_id.to_string(),
    }
}

pub(super) fn pending_status(
    outbox: &ReadingOutbox,
    storage: &Storage,
    scope: &StorageScope,
    article_key: &str,
) -> Result<Option<ReadingStatus>, StorageError> {
    for operation in outbox.pending()? {
        if operation.scope == *scope
            && operation.article_key == article_key
            && !storage.is_outbox_operation_superseded(&operation)?
        {
            return Ok(Some(from_storage_status(operation.status)));
        }
    }
    Ok(None)
}

pub(super) fn overlay_scope_pending(
    records: Vec<(String, ReadingStatus)>,
    scope: &StorageScope,
    outbox: Option<&ReadingOutbox>,
    storage: &Storage,
) -> Result<Vec<(String, ReadingStatus)>, StorageError> {
    let Some(outbox) = outbox else {
        return Ok(records);
    };
    let mut values = records
        .into_iter()
        .collect::<std::collections::BTreeMap<_, _>>();
    for operation in outbox.pending()? {
        if operation.scope != *scope || storage.is_outbox_operation_superseded(&operation)? {
            continue;
        }
        let status = from_storage_status(operation.status);
        if status == ReadingStatus::Unread {
            values.remove(&operation.article_key);
        } else {
            values.insert(operation.article_key, status);
        }
    }
    Ok(values.into_iter().collect())
}

pub(super) fn overlay_profile_pending(
    records: Vec<(ReadingScope, String, ReadingStatus)>,
    profile: &ReadingScope,
    outbox: Option<&ReadingOutbox>,
    storage: &Storage,
) -> Result<Vec<(ReadingScope, String, ReadingStatus)>, StorageError> {
    let Some(outbox) = outbox else {
        return Ok(records);
    };
    let mut values = records
        .into_iter()
        .map(|(scope, key, status)| ((scope, key), status))
        .collect::<std::collections::BTreeMap<_, _>>();
    for operation in outbox.pending()? {
        if operation.scope.account_scope() != profile.account_scope()
            || operation.scope.profile() != profile.profile()
            || operation.scope.api_scope() != STORAGE_API_SCOPE
            || operation.scope.query_fingerprint() != READING_QUERY_SCOPE
            || storage.is_outbox_operation_superseded(&operation)?
        {
            continue;
        }
        let scope = ReadingScope::new(
            operation.scope.node_scope(),
            operation.scope.account_scope(),
            operation.scope.profile(),
        )
        .expect("StorageScope contains validated reading node fields");
        let key = (scope, operation.article_key);
        let status = from_storage_status(operation.status);
        if status == ReadingStatus::Unread {
            values.remove(&key);
        } else {
            values.insert(key, status);
        }
    }
    Ok(values
        .into_iter()
        .map(|((scope, key), status)| (scope, key, status))
        .collect())
}

pub(super) fn resolve_unknown_ack(
    outbox: &mut ReadingOutbox,
    storage: &mut Storage,
    operation: ReadingOutboxOperation,
) -> Result<ReadingWriteResult, StorageError> {
    match outbox.retry_unknown(&operation) {
        Ok(OutboxAdmission::AlreadyAcknowledged(_)) => {
            Ok(write_result(&operation, ReadingWriteState::Applied))
        }
        Ok(OutboxAdmission::DurablyQueued(_)) => {
            match storage.acknowledge_outbox_operation(outbox, &operation) {
                Ok(ReadingAcknowledgeOutcome::Acknowledged) => {
                    Ok(write_result(&operation, ReadingWriteState::Applied))
                }
                Ok(ReadingAcknowledgeOutcome::NotAcknowledged) => {
                    Ok(write_result(&operation, ReadingWriteState::Pending))
                }
                Ok(ReadingAcknowledgeOutcome::Unknown) => Ok(write_result(
                    &operation,
                    ReadingWriteState::Unknown("Outbox ACK remains uncertain".into()),
                )),
                Err(error) if main_store_unavailable(&error) => Err(error),
                Err(error) => Ok(write_result(
                    &operation,
                    ReadingWriteState::Unknown(format_storage_error(error)),
                )),
            }
        }
        Ok(OutboxAdmission::Unknown(_)) => Ok(write_result(
            &operation,
            ReadingWriteState::Unknown("Outbox ACK remains uncertain".into()),
        )),
        Err(error) => Ok(write_result(
            &operation,
            ReadingWriteState::Unknown(format_storage_error(error)),
        )),
    }
}

pub(super) fn apply_with_unknown_retry(
    storage: &mut Storage,
    operation: &ReadingOutboxOperation,
) -> Result<siftivra_storage::ReadingApplyOutcome, StorageError> {
    let outcome = storage.apply_outbox_operation(operation)?;
    if outcome == siftivra_storage::ReadingApplyOutcome::Unknown {
        storage.apply_outbox_operation(operation)
    } else {
        Ok(outcome)
    }
}

pub(super) fn main_store_missing(path: &Path) -> bool {
    matches!(
        fs::symlink_metadata(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound
    )
}

pub(super) fn main_store_unavailable(error: &StorageError) -> bool {
    match error {
        StorageError::Io(_) | StorageError::OutboxBusy => true,
        error if error.is_database_unavailable() => true,
        _ => false,
    }
}

pub(super) fn format_storage_error(error: StorageError) -> String {
    format!("reading persistence error: {error:?}")
}

pub(super) fn to_storage_status(status: ReadingStatus) -> StorageReadingStatus {
    match status {
        ReadingStatus::Unread => StorageReadingStatus::Unread,
        ReadingStatus::Read => StorageReadingStatus::Read,
        ReadingStatus::Saved => StorageReadingStatus::Saved,
        ReadingStatus::Hidden => StorageReadingStatus::Hidden,
    }
}

pub(super) fn from_storage_status(status: StorageReadingStatus) -> ReadingStatus {
    match status {
        StorageReadingStatus::Unread => ReadingStatus::Unread,
        StorageReadingStatus::Read => ReadingStatus::Read,
        StorageReadingStatus::Saved => ReadingStatus::Saved,
        StorageReadingStatus::Hidden => ReadingStatus::Hidden,
    }
}

pub(super) fn storage_scope_for_reading_scope(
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
