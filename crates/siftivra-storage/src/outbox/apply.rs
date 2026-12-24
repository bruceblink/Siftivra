use super::envelope::validate_operation;
use super::*;
use rusqlite::{OptionalExtension, Transaction, params};

impl Storage {
    /// Rejects an Outbox overlay when the main store already has the same or a newer revision.
    pub fn is_outbox_operation_superseded(
        &self,
        operation: &ReadingOutboxOperation,
    ) -> Result<bool, StorageError> {
        validate_operation(operation)?;
        if self.read_pairing()? != Some(operation.pairing()) {
            return Err(StorageError::OutboxPairMismatch);
        }
        let current: Option<(i64, String, Vec<u8>)> = self
            .connection
            .query_row(
                "SELECT revision, operation_id, envelope FROM reading_state_revision
                 WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                params![
                    operation.scope.node_scope,
                    operation.scope.account_scope,
                    operation.scope.profile,
                    operation.article_key
                ],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        match current {
            Some((revision, _, _)) if revision > operation.revision => Ok(true),
            Some((revision, operation_id, envelope)) if revision == operation.revision => {
                if operation_id != operation.operation_id.to_string()
                    || envelope != operation.envelope
                {
                    return Err(StorageError::OutboxOperationConflict);
                }
                let receipt: Option<Vec<u8>> = self
                    .connection
                    .query_row(
                        "SELECT envelope FROM reading_operation_receipt WHERE operation_id = ?1",
                        [operation.operation_id.to_string()],
                        |row| row.get(0),
                    )
                    .optional()?;
                match receipt {
                    Some(receipt) if receipt == operation.envelope => Ok(true),
                    Some(_) => Err(StorageError::OutboxOperationConflict),
                    None => Err(StorageError::OutboxReceiptMissing),
                }
            }
            _ => Ok(false),
        }
    }

    /// Atomically applies an accepted operation to state, revision and receipt.
    pub fn apply_outbox_operation(
        &mut self,
        operation: &ReadingOutboxOperation,
    ) -> Result<ReadingApplyOutcome, StorageError> {
        validate_operation(operation)?;
        if self.read_pairing()? != Some(operation.pairing()) {
            return Err(StorageError::OutboxPairMismatch);
        }
        let transaction = self.connection.transaction()?;
        let outcome = apply_operation(&transaction, operation)?;
        match transaction.commit() {
            Ok(()) => Ok(outcome),
            Err(_) => Ok(ReadingApplyOutcome::Unknown),
        }
    }

    /// Removes an Outbox row only after its exact envelope has a main-store receipt.
    pub fn acknowledge_outbox_operation(
        &mut self,
        outbox: &mut ReadingOutbox,
        operation: &ReadingOutboxOperation,
    ) -> Result<ReadingAcknowledgeOutcome, StorageError> {
        validate_operation(operation)?;
        if self.read_pairing()? != Some(operation.pairing())
            || outbox.pairing != operation.pairing()
        {
            return Err(StorageError::OutboxPairMismatch);
        }
        let receipt: Option<Vec<u8>> = self
            .connection
            .query_row(
                "SELECT envelope FROM reading_operation_receipt WHERE operation_id = ?1",
                [operation.operation_id.to_string()],
                |row| row.get(0),
            )
            .optional()?;
        match receipt {
            None => Err(StorageError::OutboxReceiptMissing),
            Some(envelope) if envelope != operation.envelope => {
                Err(StorageError::OutboxOperationConflict)
            }
            Some(_) => {
                let outcome = outbox.acknowledge_exact(operation)?;
                match outcome {
                    ReadingAcknowledgeOutcome::Acknowledged => {
                        outbox.clear_unknown(operation.operation_id);
                    }
                    ReadingAcknowledgeOutcome::Unknown => {
                        outbox.mark_unknown(operation.operation_id);
                    }
                    ReadingAcknowledgeOutcome::NotAcknowledged => {}
                }
                Ok(outcome)
            }
        }
    }
}

fn apply_operation(
    transaction: &Transaction<'_>,
    operation: &ReadingOutboxOperation,
) -> Result<ReadingApplyOutcome, StorageError> {
    let receipt: Option<Vec<u8>> = transaction
        .query_row(
            "SELECT envelope FROM reading_operation_receipt WHERE operation_id = ?1",
            [operation.operation_id.to_string()],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(envelope) = receipt {
        return if envelope == operation.envelope {
            Ok(ReadingApplyOutcome::AlreadyApplied)
        } else {
            Err(StorageError::OutboxOperationConflict)
        };
    }
    if is_superseded(transaction, operation)? {
        return Ok(ReadingApplyOutcome::Superseded);
    }
    apply_reading_state(transaction, operation)?;
    apply_revision(transaction, operation)?;
    insert_receipt(transaction, operation)?;
    Ok(ReadingApplyOutcome::Applied)
}

fn is_superseded(
    transaction: &Transaction<'_>,
    operation: &ReadingOutboxOperation,
) -> Result<bool, StorageError> {
    let current: Option<(i64, String, Vec<u8>)> = transaction
        .query_row(
            "SELECT revision, operation_id, envelope FROM reading_state_revision WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
            params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    match current {
        Some((revision, _, _)) if revision > operation.revision => Ok(true),
        Some((revision, operation_id, envelope)) if revision == operation.revision => {
            if operation_id == operation.operation_id.to_string() && envelope == operation.envelope
            {
                Err(StorageError::OutboxReceiptMissing)
            } else {
                Err(StorageError::OutboxOperationConflict)
            }
        }
        _ => Ok(false),
    }
}

fn apply_reading_state(
    transaction: &Transaction<'_>,
    operation: &ReadingOutboxOperation,
) -> Result<(), StorageError> {
    if let Some(status) = operation.status.as_stored() {
        transaction.execute(
            "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(node_scope, account_scope, profile, article_key) DO UPDATE SET status = excluded.status, updated_at_ms = excluded.updated_at_ms",
            params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key, status, operation.updated_at_ms],
        )?;
    } else {
        transaction.execute(
            "DELETE FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
            params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key],
        )?;
    }
    Ok(())
}

fn apply_revision(
    transaction: &Transaction<'_>,
    operation: &ReadingOutboxOperation,
) -> Result<(), StorageError> {
    transaction.execute(
        "INSERT INTO reading_state_revision (node_scope, account_scope, profile, article_key, revision, operation_id, envelope) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(node_scope, account_scope, profile, article_key) DO UPDATE SET revision = excluded.revision, operation_id = excluded.operation_id, envelope = excluded.envelope",
        params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key, operation.revision, operation.operation_id.to_string(), operation.envelope],
    )?;
    Ok(())
}

fn insert_receipt(
    transaction: &Transaction<'_>,
    operation: &ReadingOutboxOperation,
) -> Result<(), StorageError> {
    transaction.execute(
        "DELETE FROM reading_operation_receipt
         WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
        params![
            operation.scope.node_scope,
            operation.scope.account_scope,
            operation.scope.profile,
            operation.article_key
        ],
    )?;
    transaction.execute(
        "INSERT INTO reading_operation_receipt
         (operation_id, envelope, applied_at_ms, node_scope, account_scope, profile, article_key)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            operation.operation_id.to_string(),
            operation.envelope,
            operation.updated_at_ms,
            operation.scope.node_scope,
            operation.scope.account_scope,
            operation.scope.profile,
            operation.article_key
        ],
    )?;
    Ok(())
}
