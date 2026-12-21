use super::*;
use rusqlite::{OptionalExtension, params};

impl Storage {
    pub fn put_cache_snapshot(
        &mut self,
        scope: &StorageScope,
        fetched_at_ms: i64,
        payload: &[u8],
        complete: bool,
    ) -> Result<CacheWriteOutcome, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if fetched_at_ms < 0 {
            return Err(StorageError::InvalidTimestamp);
        }
        if payload.len() > MAX_CACHE_PAYLOAD_BYTES {
            return Err(StorageError::CachePayloadTooLarge);
        }

        let scope = scope.clone();
        self.write_transaction(|transaction| {
            let existing_complete: Option<bool> = transaction
                .query_row(
                    "SELECT complete FROM cache_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND query_fingerprint = ?4",
                    params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint],
                    |row| row.get::<_, i64>(0).map(|value| value != 0),
                )
                .optional()?;
            if !complete && existing_complete == Some(true) {
                return Ok(CacheWriteOutcome::RetainedComplete);
            }
            transaction.execute(
                "INSERT INTO cache_snapshot (node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(node_scope, api_scope, account_scope, query_fingerprint) DO UPDATE SET fetched_at_ms = excluded.fetched_at_ms, payload = excluded.payload, complete = excluded.complete",
                params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint, fetched_at_ms, payload, i64::from(complete)],
            )?;
            Ok(CacheWriteOutcome::Replaced)
        })
    }

    pub fn get_cache_snapshot(
        &self,
        scope: &StorageScope,
    ) -> Result<Option<CacheSnapshot>, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        self.connection
            .query_row(
                "SELECT fetched_at_ms, payload, complete FROM cache_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND query_fingerprint = ?4",
                params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint],
                |row| {
                    Ok(CacheSnapshot {
                        scope: scope.clone(),
                        fetched_at_ms: row.get(0)?,
                        payload: row.get(1)?,
                        complete: row.get::<_, i64>(2)? != 0,
                    })
                },
            )
            .optional()
            .map_err(StorageError::from)
    }

    pub fn remove_cache_snapshot(&mut self, scope: &StorageScope) -> Result<bool, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let changed = self.connection.execute(
            "DELETE FROM cache_snapshot WHERE node_scope = ?1 AND api_scope = ?2 AND account_scope = ?3 AND query_fingerprint = ?4",
            params![scope.node_scope, scope.api_scope, scope.account_scope, scope.query_fingerprint],
        )?;
        Ok(changed == 1)
    }
}
