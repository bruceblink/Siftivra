use super::*;
use rusqlite::{OptionalExtension, params};

impl Storage {
    pub fn set_reading_state(
        &mut self,
        scope: &StorageScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<(), StorageError> {
        self.ensure_reading_mutation_available()?;
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
            return Err(StorageError::InvalidArticleKey);
        }
        if updated_at_ms < 0 {
            return Err(StorageError::InvalidTimestamp);
        }
        self.write_transaction(|transaction| {
            if let Some(status) = status.as_stored() {
                transaction.execute(
                    "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(node_scope, account_scope, profile, article_key) DO UPDATE SET status = excluded.status, updated_at_ms = excluded.updated_at_ms",
                    params![scope.node_scope, scope.account_scope, scope.profile, article_key, status, updated_at_ms],
                )?;
            } else {
                transaction.execute(
                    "DELETE FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                    params![scope.node_scope, scope.account_scope, scope.profile, article_key],
                )?;
            }
            Ok(())
        })
    }

    pub fn get_reading_state(
        &self,
        scope: &StorageScope,
        article_key: &str,
    ) -> Result<ReadingStatus, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
            return Err(StorageError::InvalidArticleKey);
        }
        self.connection
            .query_row(
                "SELECT status FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                params![scope.node_scope, scope.account_scope, scope.profile, article_key],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map(|status| status.and_then(|status| ReadingStatus::from_stored(&status)).unwrap_or(ReadingStatus::Unread))
            .map_err(StorageError::from)
    }

    /// Lists one scope's reading states in stable article-key order.
    ///
    /// The result is bounded so a worker cannot allocate without limit while
    /// hydrating a desktop profile. Invalid rows are rejected at this boundary.
    pub fn list_reading_states(
        &self,
        scope: &StorageScope,
    ) -> Result<Vec<ReadingStateRecord>, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let limit =
            i64::try_from(MAX_READING_STATES + 1).expect("reading state bound fits SQLite integer");
        let mut statement = self.connection.prepare(
            "SELECT article_key, status, updated_at_ms FROM reading_state \
             WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 \
             ORDER BY article_key LIMIT ?4",
        )?;
        let rows = statement.query_map(
            params![scope.node_scope, scope.account_scope, scope.profile, limit],
            |row| {
                let article_key: String = row.get(0)?;
                let status: String = row.get(1)?;
                let updated_at_ms: i64 = row.get(2)?;
                Ok((article_key, status, updated_at_ms))
            },
        )?;
        let mut records = Vec::new();
        for row in rows {
            let (article_key, status, updated_at_ms) = row?;
            records.push(decode_reading_state(article_key, status, updated_at_ms)?);
        }
        if records.len() > MAX_READING_STATES {
            return Err(StorageError::ExportTooLarge);
        }
        Ok(records)
    }

    /// Lists one account and profile's reading states across known services.
    ///
    /// Results are ordered by node scope and article key. The existing row
    /// limit applies across the complete account/profile result.
    pub fn list_reading_states_for_profile(
        &self,
        scope: &StorageScope,
    ) -> Result<Vec<(String, ReadingStateRecord)>, StorageError> {
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        let limit =
            i64::try_from(MAX_READING_STATES + 1).expect("reading state bound fits SQLite integer");
        let mut statement = self.connection.prepare(
            "SELECT node_scope, article_key, status, updated_at_ms FROM reading_state \
             WHERE account_scope = ?1 AND profile = ?2 \
             ORDER BY node_scope, article_key LIMIT ?3",
        )?;
        let rows =
            statement.query_map(params![scope.account_scope, scope.profile, limit], |row| {
                let node_scope: String = row.get(0)?;
                let article_key: String = row.get(1)?;
                let status: String = row.get(2)?;
                let updated_at_ms: i64 = row.get(3)?;
                Ok((node_scope, article_key, status, updated_at_ms))
            })?;
        let mut records = Vec::new();
        for row in rows {
            let (node_scope, article_key, status, updated_at_ms) = row?;
            if !valid_text(&node_scope, MAX_SCOPE_LENGTH) {
                return Err(StorageError::InvalidScope);
            }
            records.push((
                node_scope,
                decode_reading_state(article_key, status, updated_at_ms)?,
            ));
        }
        if records.len() > MAX_READING_STATES {
            return Err(StorageError::ExportTooLarge);
        }
        Ok(records)
    }

    pub fn remove_reading_state(
        &mut self,
        scope: &StorageScope,
        article_key: &str,
    ) -> Result<bool, StorageError> {
        self.ensure_reading_mutation_available()?;
        if !scope.valid() {
            return Err(StorageError::InvalidScope);
        }
        if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
            return Err(StorageError::InvalidArticleKey);
        }
        let changed = self.connection.execute(
            "DELETE FROM reading_state WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
            params![scope.node_scope, scope.account_scope, scope.profile, article_key],
        )?;
        Ok(changed == 1)
    }

    fn ensure_reading_mutation_available(&self) -> Result<(), StorageError> {
        if self.read_pairing()?.is_some() {
            return Err(StorageError::PairedReadingMutationRequiresOutbox);
        }
        Ok(())
    }
}

fn decode_reading_state(
    article_key: String,
    status: String,
    updated_at_ms: i64,
) -> Result<ReadingStateRecord, StorageError> {
    if !valid_text(&article_key, MAX_ARTICLE_KEY_LENGTH) || updated_at_ms < 0 {
        return Err(StorageError::InvalidArticleKey);
    }
    let status = ReadingStatus::from_stored(&status).ok_or(StorageError::InvalidReadingStatus)?;
    Ok(ReadingStateRecord {
        article_key,
        status,
        updated_at_ms,
    })
}
