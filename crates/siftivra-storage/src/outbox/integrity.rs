use super::*;
use rusqlite::Connection;

impl ReadingOutbox {
    pub(crate) fn validate_contents(&self) -> Result<(), StorageError> {
        let key_count: i64 =
            self.connection
                .query_row("SELECT COUNT(*) FROM outbox_revision", [], |row| row.get(0))?;
        let pending_payload: i64 = self.connection.query_row(
            "SELECT COALESCE(SUM(length(envelope)), 0) FROM outbox_pending",
            [],
            |row| row.get(0),
        )?;
        if key_count > MAX_OUTBOX_KEYS || pending_payload > MAX_PENDING_PAYLOAD_BYTES {
            return Err(StorageError::OutboxInvalidOperation);
        }
        validate_pending_revision_pairs(&self.connection)?;
        validate_revision_envelopes(&self.connection, &self.pairing)?;
        self.pending()?;
        Ok(())
    }
}

fn validate_pending_revision_pairs(connection: &Connection) -> Result<(), StorageError> {
    let inconsistent: bool = connection.query_row(
        "SELECT EXISTS (
             SELECT 1 FROM outbox_pending AS pending
             LEFT JOIN outbox_revision AS revision
               ON revision.node_scope = pending.node_scope
              AND revision.account_scope = pending.account_scope
              AND revision.profile = pending.profile
              AND revision.article_key = pending.article_key
             WHERE revision.node_scope IS NULL
                OR revision.acknowledged != 0
                OR revision.revision != pending.revision
                OR revision.operation_id != pending.operation_id
                OR revision.envelope != pending.envelope
         ) OR EXISTS (
             SELECT 1 FROM outbox_revision AS revision
             LEFT JOIN outbox_pending AS pending
               ON pending.node_scope = revision.node_scope
              AND pending.account_scope = revision.account_scope
              AND pending.profile = revision.profile
              AND pending.article_key = revision.article_key
             WHERE (revision.acknowledged = 0 AND (
                       pending.operation_id IS NULL
                    OR pending.revision != revision.revision
                    OR pending.operation_id != revision.operation_id
                    OR pending.envelope != revision.envelope
                 ))
                OR (revision.acknowledged = 1 AND pending.operation_id IS NOT NULL)
         )",
        [],
        |row| row.get(0),
    )?;
    if inconsistent {
        return Err(StorageError::OutboxInvalidOperation);
    }
    Ok(())
}

fn validate_revision_envelopes(
    connection: &Connection,
    pairing: &Pairing,
) -> Result<(), StorageError> {
    let mut statement = connection.prepare(
        "SELECT node_scope, account_scope, profile, article_key, revision,
                operation_id, envelope, acknowledged
         FROM outbox_revision ORDER BY node_scope, account_scope, profile, article_key",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let node_scope: String = row.get(0)?;
        let account_scope: String = row.get(1)?;
        let profile: String = row.get(2)?;
        let article_key: String = row.get(3)?;
        let revision: i64 = row.get(4)?;
        let operation_id: String = row.get(5)?;
        let envelope: Vec<u8> = row.get(6)?;
        let acknowledged: i64 = row.get(7)?;
        let operation = envelope::decode_operation(&envelope)?;
        if !(0..=1).contains(&acknowledged)
            || &operation.pairing() != pairing
            || operation.revision != revision
            || operation.operation_id.to_string() != operation_id
            || operation.scope.node_scope != node_scope
            || operation.scope.account_scope != account_scope
            || operation.scope.profile != profile
            || operation.article_key != article_key
        {
            return Err(StorageError::OutboxInvalidOperation);
        }
    }
    Ok(())
}
