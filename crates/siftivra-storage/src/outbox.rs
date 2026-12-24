//! Durable, scope-bound reading operations stored outside the primary database.

#[cfg(unix)]
mod admission;
#[cfg(unix)]
mod apply;
mod envelope;
mod integrity;
#[cfg(unix)]
mod path;
#[cfg(unix)]
mod schema;
#[cfg(not(unix))]
mod unsupported;

use super::*;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::collections::HashSet;
use std::path::Path;
use uuid::Uuid;

pub(super) const OUTBOX_SCHEMA_VERSION: i64 = 1;
pub(super) const MAX_OUTBOX_KEYS: i64 = 256;
pub(super) const MAX_ENVELOPE_BYTES: usize = 4 * 1024;
pub(super) const MAX_PENDING_PAYLOAD_BYTES: i64 = 1024 * 1024;
pub(super) const MAX_OUTBOX_DATABASE_BYTES: u64 = 4 * 1024 * 1024;
pub(super) const MAX_OUTBOX_TOTAL_BYTES: u64 = 8 * 1024 * 1024;
pub(super) const OUTBOX_PAGE_SIZE: u64 = 4096;
pub(super) const OUTBOX_MAX_PAGE_COUNT: i64 = 1024;

#[cfg(unix)]
pub(super) fn lock_existing_for_restore(path: &Path) -> Result<Connection, StorageError> {
    schema::lock_existing_for_restore(path)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Pairing {
    origin_id: Uuid,
    pairing_epoch: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OutboxAdmission {
    DurablyQueued(ReadingOutboxOperation),
    AlreadyAcknowledged(ReadingOutboxOperation),
    Unknown(ReadingOutboxOperation),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingOutboxOperation {
    pub origin_id: Uuid,
    pub pairing_epoch: i64,
    pub operation_id: Uuid,
    pub revision: i64,
    pub scope: StorageScope,
    pub article_key: String,
    pub status: ReadingStatus,
    pub updated_at_ms: i64,
    envelope: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingApplyOutcome {
    Applied,
    AlreadyApplied,
    Superseded,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingAcknowledgeOutcome {
    Acknowledged,
    NotAcknowledged,
    Unknown,
}

/// One exclusive writer connection for the paired reading outbox.
pub struct ReadingOutbox {
    pub(super) connection: Connection,
    pub(super) path: std::path::PathBuf,
    pairing: Pairing,
    session_unknown_operations: HashSet<Uuid>,
    pub(super) unresolved_unknown_operations: HashSet<Uuid>,
}

impl Storage {
    /// Opens an existing main database after the caller has independently opened its Outbox.
    ///
    /// This path never creates a missing main file or sidecar. The caller keeps the Outbox
    /// connection if opening the main store fails, so a later admission can remain durable.
    pub fn open_paired_with_outbox(
        storage_path: impl AsRef<Path>,
        outbox: &ReadingOutbox,
    ) -> Result<Self, StorageError> {
        #[cfg(unix)]
        {
            let (storage_path, expected_outbox_path) =
                prepare_profile_paths(storage_path.as_ref())?;
            if outbox.path != expected_outbox_path {
                return Err(StorageError::OutboxPairMismatch);
            }
            let main_pair = read_existing_pairing(&storage_path, "reading_pairing")?;
            if main_pair != Some(outbox.pairing.clone()) {
                return Err(StorageError::OutboxPairMismatch);
            }
            let storage = Self::open_existing(&storage_path)?;
            if storage.read_pairing()? != Some(outbox.pairing.clone()) {
                return Err(StorageError::OutboxPairMismatch);
            }
            Ok(storage)
        }
        #[cfg(not(unix))]
        {
            let _ = (storage_path, outbox);
            Err(StorageError::OutboxUnsupportedPlatform)
        }
    }

    /// Opens the explicit profile database and its separately committed Outbox.
    ///
    /// The profile directory must already exist and meet the private-path
    /// policy. A partial pair is preserved and rejected for explicit recovery.
    pub fn open_with_outbox(
        storage_path: impl AsRef<Path>,
    ) -> Result<(Self, ReadingOutbox), StorageError> {
        #[cfg(unix)]
        {
            let paths = path::prepare(storage_path.as_ref())?;
            let main_pair = read_existing_pairing(&paths.storage_path, "reading_pairing")?;
            let outbox_pair = if paths.outbox_exists {
                read_existing_outbox_pairing(&paths.outbox_path)?
            } else {
                None
            };
            if main_pair != outbox_pair {
                return Err(StorageError::OutboxPairMismatch);
            }
            let mut storage = Self::open(&paths.storage_path)?;
            let mut outbox = ReadingOutbox::open(paths.outbox_path)?;
            let outbox_pair = outbox.read_pairing()?;
            match (main_pair, outbox_pair) {
                (Some(main), Some(sidecar)) if main == sidecar => Ok((storage, outbox)),
                (None, None) if outbox.is_empty()? => {
                    let pairing = Pairing {
                        origin_id: envelope::new_uuid_v4()?,
                        pairing_epoch: 1,
                    };
                    outbox.store_pairing(&pairing)?;
                    storage.store_pairing(&pairing)?;
                    if storage.read_pairing()? != Some(pairing.clone())
                        || outbox.read_pairing()? != Some(pairing.clone())
                    {
                        return Err(StorageError::OutboxPairMismatch);
                    }
                    outbox.pairing = pairing;
                    Ok((storage, outbox))
                }
                _ => Err(StorageError::OutboxPairMismatch),
            }
        }
        #[cfg(not(unix))]
        {
            let _ = storage_path;
            Err(StorageError::OutboxUnsupportedPlatform)
        }
    }

    /// Exports a paired database only when no pending or uncertain state remains.
    pub fn export_snapshot_with_outbox(
        &self,
        outbox: &ReadingOutbox,
    ) -> Result<Vec<u8>, StorageError> {
        if self.read_pairing()? != Some(outbox.pairing.clone()) {
            return Err(StorageError::OutboxPairMismatch);
        }
        if !outbox.unresolved_unknown_operations.is_empty() || !outbox.pending()?.is_empty() {
            return Err(StorageError::OutboxPendingExport);
        }
        super::export::export_snapshot(self)
    }

    pub(super) fn read_pairing(&self) -> Result<Option<Pairing>, StorageError> {
        self.connection
            .query_row(
                "SELECT origin_id, pairing_epoch FROM reading_pairing WHERE singleton = 1",
                [],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()?
            .map(|(origin_id, pairing_epoch)| envelope::parse_pairing(&origin_id, pairing_epoch))
            .transpose()
    }

    pub(super) fn store_pairing(&mut self, pairing: &Pairing) -> Result<(), StorageError> {
        self.write_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO reading_pairing (singleton, origin_id, pairing_epoch) VALUES (1, ?1, ?2)",
                params![pairing.origin_id.to_string(), pairing.pairing_epoch],
            )?;
            Ok(())
        })
    }
}

#[cfg(unix)]
pub(super) fn prepare_profile_paths(
    storage_path: &Path,
) -> Result<(std::path::PathBuf, std::path::PathBuf), StorageError> {
    let paths = path::prepare(storage_path)?;
    Ok((paths.storage_path, paths.outbox_path))
}

#[cfg(unix)]
pub(super) fn validate_private_file(path: &Path) -> Result<(), StorageError> {
    path::validate_private_file(path)
}

fn read_existing_pairing(path: &Path, table: &str) -> Result<Option<Pairing>, StorageError> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() => {}
        Ok(_) => return Err(StorageError::OutboxUnsafePath),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(StorageError::OutboxUnsafePath),
    }
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(map_preflight_error)?;
    connection
        .busy_timeout(std::time::Duration::ZERO)
        .map_err(map_preflight_error)?;
    let has_table: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
            [table],
            |row| row.get(0),
        )
        .map_err(map_preflight_error)?;
    if !has_table {
        return Ok(None);
    }
    connection
        .query_row(
            &format!("SELECT origin_id, pairing_epoch FROM {table} WHERE singleton = 1"),
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()
        .map_err(map_preflight_error)?
        .map(|(origin_id, pairing_epoch)| envelope::parse_pairing(&origin_id, pairing_epoch))
        .transpose()
}

fn read_existing_outbox_pairing(path: &Path) -> Result<Option<Pairing>, StorageError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .map_err(map_preflight_error)?;
    connection
        .busy_timeout(std::time::Duration::ZERO)
        .map_err(map_preflight_error)?;
    let has_schema: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'outbox_schema_version')",
        [],
        |row| row.get(0),
    )
    .map_err(map_preflight_error)?;
    let user_table_count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |row| row.get(0),
        )
        .map_err(map_preflight_error)?;
    if !has_schema && user_table_count > 0 {
        return Err(StorageError::OutboxInvalidOperation);
    }
    if has_schema {
        let version: i64 = connection
            .query_row(
                "SELECT MAX(version) FROM outbox_schema_version",
                [],
                |row| row.get(0),
            )
            .map_err(map_preflight_error)?;
        if version != OUTBOX_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedSchemaVersion { version });
        }
        for table in ["outbox_pairing", "outbox_pending", "outbox_revision"] {
            let has_table: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    [table],
                    |row| row.get(0),
                )
                .map_err(map_preflight_error)?;
            if !has_table {
                return Err(StorageError::OutboxInvalidOperation);
            }
        }
    }
    let pairing = read_existing_pairing(path, "outbox_pairing")?;
    if pairing.is_none() {
        for table in ["outbox_pending", "outbox_revision"] {
            let has_table: bool = connection
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                    [table],
                    |row| row.get(0),
                )
                .map_err(map_preflight_error)?;
            if has_table {
                let has_rows: bool = connection
                    .query_row(
                        &format!("SELECT EXISTS(SELECT 1 FROM {table})"),
                        [],
                        |row| row.get(0),
                    )
                    .map_err(map_preflight_error)?;
                if has_rows {
                    return Err(StorageError::OutboxPairMismatch);
                }
            }
        }
    }
    Ok(pairing)
}

fn map_preflight_error(error: rusqlite::Error) -> StorageError {
    match error {
        rusqlite::Error::SqliteFailure(failure, _)
            if matches!(
                failure.code,
                rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            ) =>
        {
            StorageError::OutboxBusy
        }
        other => StorageError::Sqlite(other),
    }
}

impl ReadingOutbox {
    #[cfg(unix)]
    pub(super) fn open(path: std::path::PathBuf) -> Result<Self, StorageError> {
        let connection = schema::open(&path)?;
        Self::from_connection(path, connection)
    }

    /// Opens the existing private Outbox without opening or modifying the main database.
    ///
    /// This supports durable admission while the main database is unavailable.
    /// Applying an operation still requires a main store with the exact pairing key.
    #[cfg(unix)]
    pub fn open_for_profile(storage_path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let paths = path::prepare(storage_path.as_ref())?;
        if !paths.outbox_exists {
            return Err(StorageError::OutboxPairMismatch);
        }
        let connection = schema::open_existing(&paths.outbox_path)?;
        let outbox = Self::from_connection(paths.outbox_path, connection)?;
        if outbox.pairing.pairing_epoch <= 0 {
            return Err(StorageError::OutboxPairMismatch);
        }
        Ok(outbox)
    }

    #[cfg(not(unix))]
    pub fn open_for_profile(storage_path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let _ = storage_path;
        Err(StorageError::OutboxUnsupportedPlatform)
    }

    #[cfg(unix)]
    fn from_connection(
        path: std::path::PathBuf,
        connection: Connection,
    ) -> Result<Self, StorageError> {
        let pairing = read_outbox_pairing(&connection)?;
        let outbox = Self {
            connection,
            path,
            pairing: pairing.unwrap_or(Pairing {
                origin_id: Uuid::nil(),
                pairing_epoch: 0,
            }),
            session_unknown_operations: HashSet::new(),
            unresolved_unknown_operations: HashSet::new(),
        };
        if outbox.pairing.pairing_epoch > 0 {
            outbox.validate_contents()?;
        }
        Ok(outbox)
    }

    pub fn origin_id(&self) -> Uuid {
        self.pairing.origin_id
    }

    pub fn pairing_epoch(&self) -> i64 {
        self.pairing.pairing_epoch
    }

    pub(super) fn reset_pairing_epoch_after_clear(
        &mut self,
        pairing_epoch: i64,
    ) -> Result<(), StorageError> {
        if self.pairing.pairing_epoch.checked_add(1) != Some(pairing_epoch) {
            return Err(StorageError::OutboxPairMismatch);
        }
        self.pairing.pairing_epoch = pairing_epoch;
        self.session_unknown_operations.clear();
        self.unresolved_unknown_operations.clear();
        Ok(())
    }

    pub(super) fn mark_unknown(&mut self, operation_id: Uuid) {
        self.session_unknown_operations.insert(operation_id);
        self.unresolved_unknown_operations.insert(operation_id);
    }

    pub(super) fn clear_unknown(&mut self, operation_id: Uuid) {
        self.session_unknown_operations.remove(&operation_id);
        self.unresolved_unknown_operations.remove(&operation_id);
    }

    /// Returns pending operations in deterministic scope and article order.
    pub fn pending(&self) -> Result<Vec<ReadingOutboxOperation>, StorageError> {
        let mut statement = self.connection.prepare(
            "SELECT operation_id, revision, node_scope, account_scope, profile, article_key, envelope FROM outbox_pending ORDER BY node_scope, account_scope, profile, article_key",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, Vec<u8>>(6)?,
            ))
        })?;
        let mut operations = Vec::new();
        for row in rows {
            let (operation_id, revision, node, account, profile, article, envelope) = row?;
            let operation = envelope::decode_operation(&envelope)?;
            if operation.operation_id.to_string() != operation_id
                || operation.revision != revision
                || operation.scope.node_scope != node
                || operation.scope.account_scope != account
                || operation.scope.profile != profile
                || operation.article_key != article
                || operation.pairing() != self.pairing
            {
                return Err(StorageError::OutboxInvalidOperation);
            }
            operations.push(operation);
        }
        Ok(operations)
    }

    /// Removes only a pending row with the exact operation ID and revision.
    #[cfg(unix)]
    pub(super) fn acknowledge_exact(
        &mut self,
        operation: &ReadingOutboxOperation,
    ) -> Result<ReadingAcknowledgeOutcome, StorageError> {
        if operation.pairing() != self.pairing {
            return Err(StorageError::OutboxPairMismatch);
        }
        let transaction = self.connection.transaction()?;
        let current: Option<(i64, String, Vec<u8>, bool)> = transaction
            .query_row(
                "SELECT revision, operation_id, envelope, acknowledged FROM outbox_revision WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
                params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key],
                |row| {
                    Ok((
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get::<_, i64>(3)? == 1,
                    ))
                },
            )
            .optional()?;
        let Some((revision, operation_id, envelope, acknowledged)) = current else {
            transaction.rollback()?;
            return Ok(ReadingAcknowledgeOutcome::NotAcknowledged);
        };
        if revision != operation.revision
            || operation_id != operation.operation_id.to_string()
            || envelope != operation.envelope
        {
            transaction.rollback()?;
            return Ok(ReadingAcknowledgeOutcome::NotAcknowledged);
        }
        if acknowledged {
            transaction.rollback()?;
            return Ok(ReadingAcknowledgeOutcome::NotAcknowledged);
        }
        let pending_envelope: Option<Vec<u8>> = transaction
            .query_row(
                "SELECT envelope FROM outbox_pending WHERE operation_id = ?1 AND revision = ?2 AND node_scope = ?3 AND account_scope = ?4 AND profile = ?5 AND article_key = ?6",
                params![operation.operation_id.to_string(), operation.revision, operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key],
                |row| row.get(0),
            )
            .optional()?;
        let Some(pending_envelope) = pending_envelope else {
            transaction.rollback()?;
            return Ok(ReadingAcknowledgeOutcome::NotAcknowledged);
        };
        if pending_envelope != operation.envelope {
            return Err(StorageError::OutboxOperationConflict);
        }
        let removed = transaction.execute(
            "DELETE FROM outbox_pending WHERE operation_id = ?1 AND revision = ?2 AND node_scope = ?3 AND account_scope = ?4 AND profile = ?5 AND article_key = ?6 AND envelope = ?7",
            params![operation.operation_id.to_string(), operation.revision, operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key, operation.envelope],
        )?;
        if removed != 1 {
            return Err(StorageError::OutboxInvalidOperation);
        }
        transaction.execute(
            "UPDATE outbox_revision SET acknowledged = 1 WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4 AND operation_id = ?5 AND revision = ?6",
            params![operation.scope.node_scope, operation.scope.account_scope, operation.scope.profile, operation.article_key, operation.operation_id.to_string(), operation.revision],
        )?;
        schema::check_transaction_budget(&transaction, &self.path)?;
        match transaction.commit() {
            Ok(()) => Ok(ReadingAcknowledgeOutcome::Acknowledged),
            Err(_) => Ok(ReadingAcknowledgeOutcome::Unknown),
        }
    }

    pub(super) fn read_pairing(&self) -> Result<Option<Pairing>, StorageError> {
        read_outbox_pairing(&self.connection)
    }

    pub(super) fn store_pairing(&mut self, pairing: &Pairing) -> Result<(), StorageError> {
        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO outbox_pairing (singleton, origin_id, pairing_epoch) VALUES (1, ?1, ?2)",
            params![pairing.origin_id.to_string(), pairing.pairing_epoch],
        )?;
        transaction.commit().map_err(StorageError::from)
    }

    pub(super) fn is_empty(&self) -> Result<bool, StorageError> {
        self.connection
            .query_row(
                "SELECT NOT EXISTS(SELECT 1 FROM outbox_pending) AND NOT EXISTS(SELECT 1 FROM outbox_revision)",
                [],
                |row| row.get(0),
            )
            .map_err(StorageError::from)
    }
}

#[cfg(unix)]
pub(super) fn check_transaction_budget(
    transaction: &rusqlite::Transaction<'_>,
    path: &Path,
) -> Result<(), StorageError> {
    schema::check_transaction_budget(transaction, path)
}

fn read_outbox_pairing(connection: &Connection) -> Result<Option<Pairing>, StorageError> {
    connection
        .query_row(
            "SELECT origin_id, pairing_epoch FROM outbox_pairing WHERE singleton = 1",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?
        .map(|(origin_id, pairing_epoch)| envelope::parse_pairing(&origin_id, pairing_epoch))
        .transpose()
}

impl ReadingOutboxOperation {
    pub(super) fn pairing(&self) -> Pairing {
        Pairing {
            origin_id: self.origin_id,
            pairing_epoch: self.pairing_epoch,
        }
    }
}
