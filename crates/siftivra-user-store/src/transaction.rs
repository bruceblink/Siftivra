//! Atomic reading decisions and operation receipts in the independent user store.

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use siftivra_core::vnext::{CanonicalArticleUrl, ReaderDecisions, ReadingDecision};

use crate::{
    ReadingCommand, ReadingOutcome, ReadingReceipt, ReadingScope, ReadingState, ReadingStore,
    ReadingStoreError,
};

#[cfg(test)]
mod full_tests;

type Result<T> = std::result::Result<T, ReadingStoreError>;

/// The operation payload stored alongside its committed revision.
struct StoredReceipt {
    scope: Vec<u8>,
    version: i64,
    digest: Vec<u8>,
    field: i64,
    value: Option<i64>,
    expected: i64,
    applied: i64,
}

struct StoredState {
    revision: i64,
    read: Option<i64>,
    saved: Option<i64>,
    later: Option<i64>,
    hidden: Option<i64>,
}

impl ReadingStore {
    /// Reads the independent decisions for one scope and canonical URL.
    pub fn load(
        &self,
        scope: &ReadingScope,
        article: &CanonicalArticleUrl,
    ) -> Result<ReadingState> {
        // Compare the URL and read its decisions from the same SQLite snapshot.
        let tx = self.connection.unchecked_transaction()?;
        let exists = article_exists(&tx, article)?;
        read_state(&tx, &scope.key(), article, exists)
    }

    /// Finds the receipt for this exact command within its scope. Absence does
    /// not establish whether an operation was submitted or committed elsewhere.
    pub fn receipt(&self, command: &ReadingCommand) -> Result<Option<ReadingReceipt>> {
        let tx = self.connection.unchecked_transaction()?;
        let scope = command.scope.key();
        let Some(stored) = read_receipt(&tx, command, Some(&scope))? else {
            return Ok(None);
        };
        verify_receipt(&tx, command, &scope, &stored).map(Some)
    }

    /// Commits a decision and its receipt together. Exact retries return the
    /// original receipt even when a later decision has advanced the revision.
    pub fn apply(&mut self, command: &ReadingCommand) -> Result<ReadingOutcome> {
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let outcome = apply_in_transaction(&tx, command)?;
        if matches!(outcome, ReadingOutcome::Replayed(_)) {
            return Ok(outcome);
        }
        tx.commit().map_err(|_| ReadingStoreError::CommitUnknown)?;
        Ok(outcome)
    }
}

/// Applies a command inside the caller's transaction. The caller must commit
/// or roll back the entire operation, including its receipt.
pub(crate) fn apply_in_transaction(
    tx: &Connection,
    command: &ReadingCommand,
) -> Result<ReadingOutcome> {
    let scope = command.scope.key();
    if let Some(stored) = read_receipt(tx, command, None)? {
        let receipt = verify_receipt(tx, command, &scope, &stored)?;
        return Ok(ReadingOutcome::Replayed(receipt));
    }

    if command.scope.requires_v2() {
        let version: i32 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if version == crate::schema::PREVIOUS_VERSION {
            return Err(ReadingStoreError::InvalidScope);
        }
    }

    let exists = article_exists(tx, &command.article)?;
    let mut state = read_state(tx, &scope, &command.article, exists)?;
    if state.revision != command.expected_revision {
        return Err(ReadingStoreError::RevisionConflict);
    }
    let expected = revision_to_sql(command.expected_revision)?;
    let applied = expected
        .checked_add(1)
        .ok_or(ReadingStoreError::InvalidCommand)?;
    let receipt = ReadingReceipt {
        operation_id: command.operation_id,
        revision: u64::try_from(applied).map_err(|_| ReadingStoreError::Database)?,
    };
    let (field, value) = decision_payload(command.decision)?;
    let identity = command.article.identity();
    let version = i64::from(identity.version() as u8);
    let digest = identity.digest().as_slice();
    if !exists {
        tx.execute(
            "INSERT INTO articles(identity_version,digest,canonical_url) VALUES(?1,?2,?3)",
            params![version, digest, command.article.as_str()],
        )?;
    }
    state.decisions.apply(command.decision);
    let decisions = state.decisions;
    tx.execute(
            "INSERT INTO decisions(scope,identity_version,digest,revision,read_at,saved_at,later_at,hidden_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(scope,identity_version,digest) DO UPDATE SET
             revision=excluded.revision,read_at=excluded.read_at,saved_at=excluded.saved_at,
             later_at=excluded.later_at,hidden_at=excluded.hidden_at",
            params![
                scope, version, digest, applied, timestamp(decisions.read_at_ms)?,
                timestamp(decisions.saved_at_ms)?, timestamp(decisions.later_at_ms)?,
                timestamp(decisions.hidden_at_ms)?,
            ],
        )?;
    tx.execute(
            "INSERT INTO receipts(operation_id,scope,identity_version,digest,field,value_ms,expected_revision,applied_revision)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![command.operation_id.as_bytes().as_slice(), scope, version, digest, field, value, expected, applied],
        )?;
    Ok(ReadingOutcome::Committed(receipt))
}

fn revision_to_sql(revision: u64) -> Result<i64> {
    i64::try_from(revision).map_err(|_| ReadingStoreError::InvalidCommand)
}

fn timestamp(value: Option<u64>) -> Result<Option<i64>> {
    value.map(revision_to_sql).transpose()
}

fn decision_payload(decision: ReadingDecision) -> Result<(i64, Option<i64>)> {
    let (field, value) = match decision {
        ReadingDecision::Read(value) => (1, value),
        ReadingDecision::Saved(value) => (2, value),
        ReadingDecision::Later(value) => (3, value),
        ReadingDecision::Hidden(value) => (4, value),
    };
    Ok((field, timestamp(value)?))
}

fn article_exists(connection: &Connection, article: &CanonicalArticleUrl) -> Result<bool> {
    let identity = article.identity();
    let stored: Option<String> = connection
        .query_row(
            "SELECT canonical_url FROM articles WHERE identity_version=?1 AND digest=?2",
            params![identity.version() as u8, identity.digest().as_slice()],
            |row| row.get(0),
        )
        .optional()?;
    match stored {
        Some(url) if url != article.as_str() => Err(ReadingStoreError::IdentityMismatch),
        Some(_) => Ok(true),
        None => Ok(false),
    }
}

pub(crate) fn read_state(
    connection: &Connection,
    scope: &[u8],
    article: &CanonicalArticleUrl,
    article_exists: bool,
) -> Result<ReadingState> {
    let identity = article.identity();
    let stored: Option<StoredState> = connection
        .query_row(
            "SELECT revision,read_at,saved_at,later_at,hidden_at FROM decisions
             WHERE scope=?1 AND identity_version=?2 AND digest=?3",
            params![
                scope,
                identity.version() as u8,
                identity.digest().as_slice()
            ],
            |row| {
                Ok(StoredState {
                    revision: row.get(0)?,
                    read: row.get(1)?,
                    saved: row.get(2)?,
                    later: row.get(3)?,
                    hidden: row.get(4)?,
                })
            },
        )
        .optional()?;
    let Some(stored) = stored else {
        return Ok(ReadingState::default());
    };
    if !article_exists || stored.revision <= 0 {
        return Err(ReadingStoreError::Database);
    }
    Ok(ReadingState {
        revision: u64::try_from(stored.revision).map_err(|_| ReadingStoreError::Database)?,
        decisions: ReaderDecisions {
            read_at_ms: decode_timestamp(stored.read)?,
            saved_at_ms: decode_timestamp(stored.saved)?,
            later_at_ms: decode_timestamp(stored.later)?,
            hidden_at_ms: decode_timestamp(stored.hidden)?,
        },
    })
}

fn decode_timestamp(value: Option<i64>) -> Result<Option<u64>> {
    value
        .map(|value| u64::try_from(value).map_err(|_| ReadingStoreError::Database))
        .transpose()
}

fn read_receipt(
    connection: &Connection,
    command: &ReadingCommand,
    scope: Option<&[u8]>,
) -> Result<Option<StoredReceipt>> {
    Ok(connection
        .query_row(
            "SELECT scope,identity_version,digest,field,value_ms,expected_revision,applied_revision
             FROM receipts WHERE operation_id=?1 AND (?2 IS NULL OR scope=?2)",
            params![command.operation_id.as_bytes().as_slice(), scope],
            |row| {
                Ok(StoredReceipt {
                    scope: row.get(0)?,
                    version: row.get(1)?,
                    digest: row.get(2)?,
                    field: row.get(3)?,
                    value: row.get(4)?,
                    expected: row.get(5)?,
                    applied: row.get(6)?,
                })
            },
        )
        .optional()?)
}

fn verify_receipt(
    connection: &Connection,
    command: &ReadingCommand,
    scope: &[u8],
    stored: &StoredReceipt,
) -> Result<ReadingReceipt> {
    let identity = command.article.identity();
    let (field, value) = decision_payload(command.decision)?;
    let expected = revision_to_sql(command.expected_revision)?;
    let applied = expected
        .checked_add(1)
        .ok_or(ReadingStoreError::InvalidCommand)?;
    if stored.scope.as_slice() != scope
        || stored.version != i64::from(identity.version() as u8)
        || stored.digest.as_slice() != identity.digest().as_slice()
        || stored.field != field
        || stored.value != value
        || stored.expected != expected
        || stored.applied != applied
    {
        return Err(ReadingStoreError::OperationConflict);
    }
    if !article_exists(connection, &command.article)? {
        return Err(ReadingStoreError::Database);
    }
    let state = read_state(connection, scope, &command.article, true)?;
    let applied = u64::try_from(stored.applied).map_err(|_| ReadingStoreError::Database)?;
    if state.revision < applied {
        return Err(ReadingStoreError::Database);
    }
    Ok(ReadingReceipt {
        operation_id: command.operation_id,
        revision: applied,
    })
}
