//! The paired Outbox requires Unix private-file checks and locking.

use super::*;

impl ReadingOutbox {
    pub fn admit(
        &mut self,
        _scope: &StorageScope,
        _article_key: &str,
        _status: ReadingStatus,
        _updated_at_ms: i64,
    ) -> Result<OutboxAdmission, StorageError> {
        Err(StorageError::OutboxUnsupportedPlatform)
    }

    pub fn retry_unknown(
        &mut self,
        _operation: &ReadingOutboxOperation,
    ) -> Result<OutboxAdmission, StorageError> {
        Err(StorageError::OutboxUnsupportedPlatform)
    }
}

impl Storage {
    pub fn is_outbox_operation_superseded(
        &self,
        _operation: &ReadingOutboxOperation,
    ) -> Result<bool, StorageError> {
        Err(StorageError::OutboxUnsupportedPlatform)
    }

    pub fn apply_outbox_operation(
        &mut self,
        _operation: &ReadingOutboxOperation,
    ) -> Result<ReadingApplyOutcome, StorageError> {
        Err(StorageError::OutboxUnsupportedPlatform)
    }

    pub fn acknowledge_outbox_operation(
        &mut self,
        _outbox: &mut ReadingOutbox,
        _operation: &ReadingOutboxOperation,
    ) -> Result<ReadingAcknowledgeOutcome, StorageError> {
        Err(StorageError::OutboxUnsupportedPlatform)
    }
}
