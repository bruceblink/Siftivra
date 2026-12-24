use super::envelope::{encode_envelope, new_uuid_v4, validate_admission, validate_operation};
use super::*;
use rusqlite::{OptionalExtension, params};

struct LatestRevision {
    revision: i64,
    operation_id: String,
    envelope: Vec<u8>,
    acknowledged: bool,
}

impl ReadingOutbox {
    /// Creates or coalesces one bounded durable target state.
    pub fn admit(
        &mut self,
        scope: &StorageScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<OutboxAdmission, StorageError> {
        if !self.unresolved_unknown_operations.is_empty() {
            return Err(StorageError::OutboxUnknownResolutionRequired);
        }
        let operation_id = new_uuid_v4()?;
        validate_admission(scope, article_key, updated_at_ms, operation_id)?;
        let operation =
            self.build_operation(scope, article_key, status, updated_at_ms, operation_id)?;
        self.commit_operation(operation)
    }

    /// Retries an uncertain commit with its original ID, envelope and revision.
    pub fn retry_unknown(
        &mut self,
        operation: &ReadingOutboxOperation,
    ) -> Result<OutboxAdmission, StorageError> {
        validate_operation(operation)?;
        if operation.pairing() != self.pairing {
            return Err(StorageError::OutboxPairMismatch);
        }
        if !self
            .session_unknown_operations
            .contains(&operation.operation_id)
        {
            return Err(StorageError::OutboxUnknownRetryNotCurrentSession);
        }
        if let Some(existing) = self.pending_by_id(operation.operation_id)? {
            return if existing.envelope == operation.envelope {
                self.clear_unknown(operation.operation_id);
                Ok(OutboxAdmission::DurablyQueued(existing))
            } else {
                Err(StorageError::OutboxOperationConflict)
            };
        }
        match self.latest_revision(operation)? {
            None if operation.revision == 1 => self.commit_operation(operation.clone()),
            None => Err(StorageError::OutboxInvalidOperation),
            Some(latest)
                if latest.revision == operation.revision
                    && latest.operation_id == operation.operation_id.to_string()
                    && latest.envelope == operation.envelope =>
            {
                if latest.acknowledged {
                    self.clear_unknown(operation.operation_id);
                    Ok(OutboxAdmission::AlreadyAcknowledged(operation.clone()))
                } else {
                    Err(StorageError::OutboxInvalidOperation)
                }
            }
            Some(latest) if latest.revision > operation.revision => {
                Err(StorageError::OutboxStaleRevision)
            }
            Some(latest) if latest.revision == operation.revision => {
                Err(StorageError::OutboxOperationConflict)
            }
            Some(latest) if latest.revision.checked_add(1) == Some(operation.revision) => {
                self.commit_operation(operation.clone())
            }
            Some(_) => Err(StorageError::OutboxInvalidOperation),
        }
    }

    fn build_operation(
        &self,
        scope: &StorageScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
        operation_id: Uuid,
    ) -> Result<ReadingOutboxOperation, StorageError> {
        let key_count: i64 =
            self.connection
                .query_row("SELECT COUNT(*) FROM outbox_revision", [], |row| row.get(0))?;
        let current_revision: Option<i64> = self
            .connection
            .query_row(
                "SELECT revision FROM outbox_revision WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                params![scope.node_scope, scope.account_scope, scope.profile, article_key],
                |row| row.get(0),
            )
            .optional()?;
        if current_revision.is_none() && key_count >= MAX_OUTBOX_KEYS {
            return Err(StorageError::OutboxCapacity);
        }
        let revision = current_revision
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(StorageError::OutboxCapacity)?;
        let envelope = encode_envelope(
            &self.pairing,
            operation_id,
            revision,
            scope,
            article_key,
            status,
            updated_at_ms,
        )?;
        self.build_envelope_operation(envelope)
    }

    fn build_envelope_operation(
        &self,
        envelope: Vec<u8>,
    ) -> Result<ReadingOutboxOperation, StorageError> {
        if envelope.len() > MAX_ENVELOPE_BYTES {
            return Err(StorageError::OutboxEnvelopeTooLarge);
        }
        let operation = envelope::decode_operation(&envelope)?;
        if operation.pairing() != self.pairing {
            return Err(StorageError::OutboxPairMismatch);
        }
        Ok(operation)
    }

    fn latest_revision(
        &self,
        operation: &ReadingOutboxOperation,
    ) -> Result<Option<LatestRevision>, StorageError> {
        self.connection
            .query_row(
                "SELECT revision, operation_id, envelope, acknowledged FROM outbox_revision WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key],
                |row| {
                    Ok(LatestRevision {
                        revision: row.get(0)?,
                        operation_id: row.get(1)?,
                        envelope: row.get(2)?,
                        acknowledged: row.get::<_, i64>(3)? == 1,
                    })
                },
            )
            .optional()
            .map_err(StorageError::from)
    }

    fn commit_operation(
        &mut self,
        operation: ReadingOutboxOperation,
    ) -> Result<OutboxAdmission, StorageError> {
        if self.write_pending(&operation)? {
            self.clear_unknown(operation.operation_id);
            Ok(OutboxAdmission::DurablyQueued(operation))
        } else {
            self.mark_unknown(operation.operation_id);
            Ok(OutboxAdmission::Unknown(operation))
        }
    }

    fn write_pending(&mut self, operation: &ReadingOutboxOperation) -> Result<bool, StorageError> {
        let current_payload: i64 = self.connection.query_row(
            "SELECT COALESCE(SUM(length(envelope)), 0) FROM outbox_pending WHERE NOT (node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4)",
            params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key],
            |row| row.get(0),
        )?;
        let new_payload = current_payload
            .checked_add(
                i64::try_from(operation.envelope.len())
                    .map_err(|_| StorageError::OutboxPayloadTooLarge)?,
            )
            .ok_or(StorageError::OutboxPayloadTooLarge)?;
        if new_payload > MAX_PENDING_PAYLOAD_BYTES {
            return Err(StorageError::OutboxPayloadTooLarge);
        }
        schema::check_disk_budget(&self.connection, &self.path)?;
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO outbox_revision (node_scope, account_scope, profile, article_key, revision, operation_id, envelope, acknowledged) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 0) ON CONFLICT(node_scope, account_scope, profile, article_key) DO UPDATE SET revision = excluded.revision, operation_id = excluded.operation_id, envelope = excluded.envelope, acknowledged = 0",
            params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key, operation.revision, operation.operation_id.to_string(), operation.envelope],
        )?;
        transaction.execute(
            "INSERT INTO outbox_pending (operation_id, revision, node_scope, account_scope, profile, article_key, envelope) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(node_scope, account_scope, profile, article_key) DO UPDATE SET operation_id = excluded.operation_id, revision = excluded.revision, envelope = excluded.envelope",
            params![operation.operation_id.to_string(), operation.revision, operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key, operation.envelope],
        )?;
        schema::check_transaction_budget(&transaction, &self.path)?;
        Ok(transaction.commit().is_ok())
    }

    fn pending_by_id(
        &self,
        operation_id: Uuid,
    ) -> Result<Option<ReadingOutboxOperation>, StorageError> {
        self.connection
            .query_row(
                "SELECT envelope FROM outbox_pending WHERE operation_id = ?1",
                [operation_id.to_string()],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?
            .map(|envelope| envelope::decode_operation(&envelope))
            .transpose()
    }
}
