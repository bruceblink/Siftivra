//! Streaming snapshots of the independent URL reading store.
//!
//! The format contains private URLs and scope values in plaintext. It includes
//! every receipt, and excludes legacy storage and caches. Callers must perform
//! I/O off the UI thread and publish an output only after export succeeds.

mod format;

use std::io::{BufRead, Read, Write};
use std::path::Path;

use rusqlite::{Connection, TransactionBehavior};
use sha2::{Digest, Sha256};
use siftivra_core::vnext::CanonicalArticleUrl;
use uuid::Uuid;

use crate::transaction::{apply_in_transaction, read_state};
use crate::{ReadingCommand, ReadingOutcome, ReadingState, ReadingStore, ReadingStoreError};
use format::{FORMAT, MAX_LINE_BYTES, Operation, Record, VERSION, scope_parts};

type Result<T> = std::result::Result<T, ReadingStoreError>;

impl ReadingStore {
    /// Writes one consistent snapshot with bounded per-record memory. A failed
    /// export may have written a prefix, which lacks a valid final record.
    pub fn export_snapshot(&self, output: &mut impl Write) -> Result<()> {
        let source = self.connection.unchecked_transaction()?;
        let mut hash = Sha256::new();
        write_hashed(
            output,
            &mut hash,
            &Record::Header {
                format: FORMAT.into(),
                version: VERSION,
            },
        )?;
        let count = export_operations(&source, output, &mut hash)?;
        write_record(
            output,
            &Record::End {
                count,
                sha256: format!("{:x}", hash.finalize()),
            },
        )?;
        Ok(())
    }

    /// Restores only into a new private profile. All operations and the final
    /// checksum are checked in one transaction before commit. On failure a
    /// newly created empty profile may remain. CommitUnknown requires opening
    /// that profile to check the outcome before attempting another restore.
    pub fn import_snapshot_to_new(
        profile: impl AsRef<Path>,
        input: &mut impl BufRead,
    ) -> Result<Self> {
        let header = read_header(input)?;
        let mut store = Self::create(profile)?;
        restore_stream(&mut store, input, &header)?;
        Ok(store)
    }
}

fn write_record(output: &mut impl Write, record: &Record) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec(record).map_err(|_| ReadingStoreError::InvalidSnapshot)?;
    bytes.push(b'\n');
    if bytes.len() > MAX_LINE_BYTES {
        return Err(ReadingStoreError::SnapshotTooLarge);
    }
    output
        .write_all(&bytes)
        .map_err(|_| ReadingStoreError::Io)?;
    Ok(bytes)
}

fn write_hashed(output: &mut impl Write, hash: &mut Sha256, record: &Record) -> Result<()> {
    hash.update(write_record(output, record)?);
    Ok(())
}

fn read_record(input: &mut impl BufRead) -> Result<Option<(Record, Vec<u8>)>> {
    let mut bytes = Vec::new();
    (&mut *input)
        .take((MAX_LINE_BYTES + 1) as u64)
        .read_until(b'\n', &mut bytes)
        .map_err(|_| ReadingStoreError::Io)?;
    if bytes.is_empty() {
        return Ok(None);
    }
    if bytes.len() > MAX_LINE_BYTES {
        return Err(ReadingStoreError::SnapshotTooLarge);
    }
    if bytes.last() != Some(&b'\n') {
        return Err(ReadingStoreError::InvalidSnapshot);
    }
    let record = serde_json::from_slice(&bytes).map_err(|_| ReadingStoreError::InvalidSnapshot)?;
    Ok(Some((record, bytes)))
}

fn read_header(input: &mut impl BufRead) -> Result<Vec<u8>> {
    match read_record(input)? {
        Some((Record::Header { format, version }, bytes))
            if format == FORMAT && version == VERSION =>
        {
            Ok(bytes)
        }
        _ => Err(ReadingStoreError::InvalidSnapshot),
    }
}

fn restore_stream(store: &mut ReadingStore, input: &mut impl BufRead, header: &[u8]) -> Result<()> {
    let tx = store
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut hash = Sha256::new();
    hash.update(header);
    let mut count = 0_u64;
    loop {
        match read_record(input)? {
            Some((Record::Operation { operation }, bytes)) => {
                require_new_operation(&tx, &operation.command()?)?;
                hash.update(bytes);
                count = count
                    .checked_add(1)
                    .ok_or(ReadingStoreError::SnapshotTooLarge)?;
            }
            Some((
                Record::End {
                    count: expected,
                    sha256,
                },
                _,
            )) => {
                if expected != count
                    || sha256 != format!("{:x}", hash.finalize())
                    || !input
                        .fill_buf()
                        .map_err(|_| ReadingStoreError::Io)?
                        .is_empty()
                {
                    return Err(ReadingStoreError::InvalidSnapshot);
                }
                return tx.commit().map_err(|_| ReadingStoreError::CommitUnknown);
            }
            _ => return Err(ReadingStoreError::InvalidSnapshot),
        }
    }
}

fn require_new_operation(tx: &Connection, command: &ReadingCommand) -> Result<()> {
    match apply_in_transaction(tx, command) {
        Ok(ReadingOutcome::Committed(_)) => Ok(()),
        Ok(ReadingOutcome::Replayed(_))
        | Err(ReadingStoreError::RevisionConflict)
        | Err(ReadingStoreError::OperationConflict) => Err(ReadingStoreError::InvalidSnapshot),
        Err(error) => Err(error),
    }
}

struct SnapshotRow {
    operation: Operation,
    identity_version: i64,
    digest: Vec<u8>,
    applied: i64,
    current_revision: i64,
}

struct Group {
    scope: Vec<u8>,
    article: CanonicalArticleUrl,
    state: ReadingState,
}

fn export_operations(
    source: &Connection,
    output: &mut impl Write,
    hash: &mut Sha256,
) -> Result<u64> {
    let mut statement = source.prepare(
        "SELECT r.operation_id,r.scope,a.canonical_url,r.identity_version,r.digest,
                r.field,r.value_ms,r.expected_revision,r.applied_revision,d.revision
         FROM receipts r JOIN articles a
           ON a.identity_version=r.identity_version AND a.digest=r.digest
         JOIN decisions d ON d.scope=r.scope AND d.identity_version=r.identity_version
                         AND d.digest=r.digest
         ORDER BY r.scope,r.identity_version,r.digest,r.applied_revision,r.operation_id",
    )?;
    let mut rows = statement.query([])?;
    let mut group: Option<Group> = None;
    let mut count = 0_u64;
    let mut completed = 0_i64;
    while let Some(row) = rows.next()? {
        let entry = decode_row(row)?;
        let command = entry.operation.command()?;
        validate_row(&entry, &command)?;
        let scope = command.scope.key();
        if group
            .as_ref()
            .is_none_or(|g| g.scope != scope || g.article != command.article)
        {
            group = Some(Group {
                scope,
                article: command.article.clone(),
                state: ReadingState::default(),
            });
        }
        let group = group.as_mut().expect("group initialized");
        if group.state.revision != command.expected_revision {
            return Err(ReadingStoreError::InvalidSnapshot);
        }
        group.state.decisions.apply(command.decision);
        group.state.revision += 1;
        if entry.applied == entry.current_revision {
            if read_state(source, &group.scope, &group.article, true)? != group.state {
                return Err(ReadingStoreError::InvalidSnapshot);
            }
            completed += 1;
        }
        write_hashed(
            output,
            hash,
            &Record::Operation {
                operation: entry.operation,
            },
        )?;
        count = count
            .checked_add(1)
            .ok_or(ReadingStoreError::SnapshotTooLarge)?;
    }
    let receipts: i64 = source.query_row("SELECT count(*) FROM receipts", [], |r| r.get(0))?;
    let decisions: i64 = source.query_row("SELECT count(*) FROM decisions", [], |r| r.get(0))?;
    if u64::try_from(receipts).ok() != Some(count) || decisions != completed {
        return Err(ReadingStoreError::InvalidSnapshot);
    }
    Ok(count)
}

fn validate_row(entry: &SnapshotRow, command: &ReadingCommand) -> Result<()> {
    let identity = command.article.identity();
    if entry.identity_version != i64::from(identity.version() as u8)
        || entry.digest != identity.digest().as_slice()
        || entry.applied
            != i64::try_from(command.expected_revision + 1)
                .map_err(|_| ReadingStoreError::InvalidSnapshot)?
        || entry.applied > entry.current_revision
    {
        return Err(ReadingStoreError::InvalidSnapshot);
    }
    Ok(())
}

fn decode_row(row: &rusqlite::Row<'_>) -> Result<SnapshotRow> {
    let id: Vec<u8> = row.get(0)?;
    let scope: Vec<u8> = row.get(1)?;
    let value: Option<i64> = row.get(6)?;
    let expected: i64 = row.get(7)?;
    let invalid = ReadingStoreError::InvalidSnapshot;
    Ok(SnapshotRow {
        operation: Operation {
            id: Uuid::from_slice(&id).map_err(|_| invalid)?,
            scope: scope_parts(&scope)?,
            url: row.get(2)?,
            field: u8::try_from(row.get::<_, i64>(5)?).map_err(|_| invalid)?,
            value: value.map(u64::try_from).transpose().map_err(|_| invalid)?,
            expected_revision: u64::try_from(expected).map_err(|_| invalid)?,
        },
        identity_version: row.get(3)?,
        digest: row.get(4)?,
        applied: row.get(8)?,
        current_revision: row.get(9)?,
    })
}

#[cfg(test)]
mod tests;
