//! Consistent in-memory backup of the main reading store and its Outbox.

use super::export::MAX_EXPORT_BYTES;
use super::*;
use rusqlite::{Connection, MAIN_DB, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::{Uuid, Variant};

const PAIR_BACKUP_MANIFEST_VERSION: u32 = 1;
const MAIN_BACKUP_FILE_NAME: &str = "main.sqlite";
const OUTBOX_BACKUP_FILE_NAME: &str = "reading-outbox.sqlite";
const PAIR_BACKUP_ARCHIVE_MAGIC: &[u8; 8] = b"SIFTPAIR";
// Reuses the JSON export bound, adds the 4 MiB Outbox database limit, a 1 KiB
// allowance for the fixed manifest fields, and the 32-byte archive header.
const PAIR_BACKUP_MANIFEST_MAX_BYTES: usize = 1024;
const PAIR_BACKUP_ARCHIVE_HEADER_BYTES: usize = 32;
const MAX_PAIR_BACKUP_ARCHIVE_BYTES: usize = MAX_EXPORT_BYTES
    + outbox::MAX_OUTBOX_DATABASE_BYTES as usize
    + PAIR_BACKUP_MANIFEST_MAX_BYTES
    + PAIR_BACKUP_ARCHIVE_HEADER_BYTES;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReadingPairBackupManifest {
    pub manifest_schema_version: u32,
    pub main_schema_version: i64,
    pub outbox_schema_version: i64,
    pub origin_id: Uuid,
    pub pairing_epoch: i64,
    pub main_file_name: String,
    pub outbox_file_name: String,
    pub main_sha256: String,
    pub outbox_sha256: String,
}

/// A consistent pair of SQLite database images and their verification manifest.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingPairBackup {
    pub manifest: ReadingPairBackupManifest,
    pub main_database: Vec<u8>,
    pub outbox_database: Vec<u8>,
}

impl ReadingPairBackup {
    /// Builds and validates a backup from manifest JSON and two database files.
    pub fn from_parts(
        manifest_json: &[u8],
        main_database: Vec<u8>,
        outbox_database: Vec<u8>,
    ) -> Result<Self, StorageError> {
        check_pair_backup_size(
            main_database.len(),
            outbox_database.len(),
            manifest_json.len(),
        )?;
        let manifest = serde_json::from_slice(manifest_json)
            .map_err(|_| StorageError::OutboxPairBackupInvalid)?;
        let backup = Self {
            manifest,
            main_database,
            outbox_database,
        };
        backup.verify_manifest()?;
        Ok(backup)
    }

    pub fn manifest_json(&self) -> Result<Vec<u8>, StorageError> {
        self.verify_manifest()?;
        let manifest = serde_json::to_vec(&self.manifest)
            .map_err(|_| StorageError::OutboxPairBackupInvalid)?;
        check_pair_backup_size(
            self.main_database.len(),
            self.outbox_database.len(),
            manifest.len(),
        )?;
        Ok(manifest)
    }

    /// Encodes the manifest and both files into one length-prefixed archive.
    pub fn archive_bytes(&self) -> Result<Vec<u8>, StorageError> {
        let manifest = self.manifest_json()?;
        let capacity = check_pair_backup_size(
            self.main_database.len(),
            self.outbox_database.len(),
            manifest.len(),
        )?;
        let manifest_length =
            u64::try_from(manifest.len()).map_err(|_| StorageError::OutboxPairBackupInvalid)?;
        let main_length = u64::try_from(self.main_database.len())
            .map_err(|_| StorageError::OutboxPairBackupInvalid)?;
        let outbox_length = u64::try_from(self.outbox_database.len())
            .map_err(|_| StorageError::OutboxPairBackupInvalid)?;
        let mut archive = Vec::with_capacity(capacity);
        archive.extend_from_slice(PAIR_BACKUP_ARCHIVE_MAGIC);
        archive.extend_from_slice(&manifest_length.to_be_bytes());
        archive.extend_from_slice(&main_length.to_be_bytes());
        archive.extend_from_slice(&outbox_length.to_be_bytes());
        archive.extend_from_slice(&manifest);
        archive.extend_from_slice(&self.main_database);
        archive.extend_from_slice(&self.outbox_database);
        Ok(archive)
    }

    /// Reads a single-file archive and validates its manifest hashes.
    pub fn from_archive_bytes(archive: &[u8]) -> Result<Self, StorageError> {
        if archive.len() > MAX_PAIR_BACKUP_ARCHIVE_BYTES {
            return Err(StorageError::ExportTooLarge);
        }
        if archive.len() < PAIR_BACKUP_ARCHIVE_HEADER_BYTES
            || &archive[..8] != PAIR_BACKUP_ARCHIVE_MAGIC
        {
            return Err(StorageError::OutboxPairBackupInvalid);
        }
        let manifest_length = read_archive_length(archive, 8)?;
        let main_length = read_archive_length(archive, 16)?;
        let outbox_length = read_archive_length(archive, 24)?;
        check_pair_backup_size(
            usize::try_from(main_length).map_err(|_| StorageError::ExportTooLarge)?,
            usize::try_from(outbox_length).map_err(|_| StorageError::ExportTooLarge)?,
            usize::try_from(manifest_length).map_err(|_| StorageError::ExportTooLarge)?,
        )?;
        let total_length = [manifest_length, main_length, outbox_length]
            .into_iter()
            .try_fold(32_u64, u64::checked_add)
            .ok_or(StorageError::OutboxPairBackupInvalid)?;
        if usize::try_from(total_length).ok() != Some(archive.len()) {
            return Err(StorageError::OutboxPairBackupInvalid);
        }
        let mut offset = 32_usize;
        let manifest = read_archive_part(archive, &mut offset, manifest_length)?;
        let main_database = read_archive_part(archive, &mut offset, main_length)?;
        let outbox_database = read_archive_part(archive, &mut offset, outbox_length)?;
        Self::from_parts(&manifest, main_database, outbox_database)
    }

    pub(super) fn verify_manifest(&self) -> Result<(), StorageError> {
        check_pair_backup_size(
            self.main_database.len(),
            self.outbox_database.len(),
            PAIR_BACKUP_MANIFEST_MAX_BYTES,
        )?;
        if self.manifest.manifest_schema_version != PAIR_BACKUP_MANIFEST_VERSION
            || self.manifest.main_schema_version != SCHEMA_VERSION
            || self.manifest.outbox_schema_version != outbox::OUTBOX_SCHEMA_VERSION
            || !is_pair_origin(self.manifest.origin_id)
            || self.manifest.pairing_epoch <= 0
            || self.manifest.main_file_name != MAIN_BACKUP_FILE_NAME
            || self.manifest.outbox_file_name != OUTBOX_BACKUP_FILE_NAME
            || self.manifest.main_sha256 != sha256_hex(&self.main_database)
            || self.manifest.outbox_sha256 != sha256_hex(&self.outbox_database)
        {
            return Err(StorageError::OutboxPairBackupInvalid);
        }
        Ok(())
    }
}

fn read_archive_length(archive: &[u8], offset: usize) -> Result<u64, StorageError> {
    let end = offset
        .checked_add(8)
        .ok_or(StorageError::OutboxPairBackupInvalid)?;
    let bytes: [u8; 8] = archive
        .get(offset..end)
        .ok_or(StorageError::OutboxPairBackupInvalid)?
        .try_into()
        .map_err(|_| StorageError::OutboxPairBackupInvalid)?;
    Ok(u64::from_be_bytes(bytes))
}

fn read_archive_part(
    archive: &[u8],
    offset: &mut usize,
    length: u64,
) -> Result<Vec<u8>, StorageError> {
    let length = usize::try_from(length).map_err(|_| StorageError::OutboxPairBackupInvalid)?;
    let end = offset
        .checked_add(length)
        .ok_or(StorageError::OutboxPairBackupInvalid)?;
    let part = archive
        .get(*offset..end)
        .ok_or(StorageError::OutboxPairBackupInvalid)?
        .to_vec();
    *offset = end;
    Ok(part)
}

impl Storage {
    /// Copies a frozen main/Outbox pair. Pending operations are preserved.
    pub fn export_pair_backup(
        &mut self,
        outbox: &mut ReadingOutbox,
    ) -> Result<ReadingPairBackup, StorageError> {
        if !outbox.unresolved_unknown_operations.is_empty() {
            return Err(StorageError::OutboxPendingExport);
        }
        outbox.validate_contents()?;
        let mut main = FrozenConnection::begin(&mut self.connection)?;
        let mut sidecar = FrozenConnection::begin(&mut outbox.connection)?;
        let main_pairing = read_pairing(main.connection(), "reading_pairing")?;
        let outbox_pairing = read_pairing(sidecar.connection(), "outbox_pairing")?;
        if main_pairing.is_none() || main_pairing != outbox_pairing {
            return Err(StorageError::OutboxPairMismatch);
        }
        let (origin_id, pairing_epoch) = main_pairing.expect("checked paired state");
        let main_schema_version = read_schema_version(main.connection(), "schema_version")?;
        let outbox_schema_version =
            read_schema_version(sidecar.connection(), "outbox_schema_version")?;
        if main_schema_version != SCHEMA_VERSION
            || outbox_schema_version != outbox::OUTBOX_SCHEMA_VERSION
        {
            return Err(StorageError::OutboxPairBackupInvalid);
        }
        check_snapshot_page_budget(main.connection(), MAX_EXPORT_BYTES)?;
        check_snapshot_page_budget(
            sidecar.connection(),
            usize::try_from(outbox::MAX_OUTBOX_DATABASE_BYTES)
                .map_err(|_| StorageError::OutboxDiskBudgetExceeded)?,
        )?;

        let main_database = main.snapshot()?;
        let outbox_database = sidecar.snapshot()?;
        check_pair_backup_size(
            main_database.len(),
            outbox_database.len(),
            PAIR_BACKUP_MANIFEST_MAX_BYTES,
        )?;
        sidecar.release()?;
        main.release()?;

        let backup = ReadingPairBackup {
            manifest: ReadingPairBackupManifest {
                manifest_schema_version: PAIR_BACKUP_MANIFEST_VERSION,
                main_schema_version,
                outbox_schema_version,
                origin_id,
                pairing_epoch,
                main_file_name: MAIN_BACKUP_FILE_NAME.to_owned(),
                outbox_file_name: OUTBOX_BACKUP_FILE_NAME.to_owned(),
                main_sha256: sha256_hex(&main_database),
                outbox_sha256: sha256_hex(&outbox_database),
            },
            main_database,
            outbox_database,
        };
        backup.verify_manifest()?;
        Ok(backup)
    }
}

fn check_snapshot_page_budget(
    connection: &Connection,
    maximum_bytes: usize,
) -> Result<(), StorageError> {
    let page_count: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    check_page_byte_budget(page_count, page_size, maximum_bytes)
}

fn check_page_byte_budget(
    page_count: i64,
    page_size: i64,
    maximum_bytes: usize,
) -> Result<(), StorageError> {
    let page_bytes = u64::try_from(page_count)
        .ok()
        .and_then(|count| count.checked_mul(u64::try_from(page_size).ok()?))
        .ok_or(StorageError::ExportTooLarge)?;
    if page_bytes > u64::try_from(maximum_bytes).map_err(|_| StorageError::ExportTooLarge)? {
        return Err(StorageError::ExportTooLarge);
    }
    Ok(())
}

fn check_pair_backup_size(
    main_length: usize,
    outbox_length: usize,
    manifest_length: usize,
) -> Result<usize, StorageError> {
    if main_length > MAX_EXPORT_BYTES
        || outbox_length
            > usize::try_from(outbox::MAX_OUTBOX_DATABASE_BYTES)
                .map_err(|_| StorageError::ExportTooLarge)?
        || manifest_length > PAIR_BACKUP_MANIFEST_MAX_BYTES
    {
        return Err(StorageError::ExportTooLarge);
    }
    let total = PAIR_BACKUP_ARCHIVE_HEADER_BYTES
        .checked_add(manifest_length)
        .and_then(|size| size.checked_add(main_length))
        .and_then(|size| size.checked_add(outbox_length))
        .ok_or(StorageError::ExportTooLarge)?;
    if total > MAX_PAIR_BACKUP_ARCHIVE_BYTES {
        return Err(StorageError::ExportTooLarge);
    }
    Ok(total)
}

struct FrozenConnection<'a> {
    connection: &'a mut Connection,
    active: bool,
}

impl<'a> FrozenConnection<'a> {
    fn begin(connection: &'a mut Connection) -> Result<Self, StorageError> {
        connection.execute_batch("BEGIN EXCLUSIVE;")?;
        Ok(Self {
            connection,
            active: true,
        })
    }

    fn connection(&self) -> &Connection {
        self.connection
    }

    fn snapshot(&mut self) -> Result<Vec<u8>, StorageError> {
        Ok(self.connection.serialize(MAIN_DB)?.to_vec())
    }

    fn release(mut self) -> Result<(), StorageError> {
        self.connection.execute_batch("ROLLBACK;")?;
        self.active = false;
        Ok(())
    }
}

impl Drop for FrozenConnection<'_> {
    fn drop(&mut self) {
        if self.active {
            let _ = self.connection.execute_batch("ROLLBACK;");
        }
    }
}

fn read_pairing(connection: &Connection, table: &str) -> Result<Option<(Uuid, i64)>, StorageError> {
    let pairing = connection
        .query_row(
            &format!("SELECT origin_id, pairing_epoch FROM {table} WHERE singleton = 1"),
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?
        .map(|(origin_id, epoch)| {
            let origin_id =
                Uuid::parse_str(&origin_id).map_err(|_| StorageError::OutboxPairMismatch)?;
            if !is_pair_origin(origin_id) || epoch <= 0 {
                return Err(StorageError::OutboxPairMismatch);
            }
            Ok((origin_id, epoch))
        })
        .transpose()?;
    Ok(pairing)
}

fn read_schema_version(connection: &Connection, table: &str) -> Result<i64, StorageError> {
    connection
        .query_row(&format!("SELECT MAX(version) FROM {table}"), [], |row| {
            row.get(0)
        })
        .map_err(StorageError::from)
}

fn is_pair_origin(origin_id: Uuid) -> bool {
    origin_id.get_version_num() == 4 && origin_id.get_variant() == Variant::RFC4122
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let high = usize::from(byte >> 4);
        let low = usize::from(byte & 0x0f);
        output.push(char::from(b"0123456789abcdef"[high]));
        output.push(char::from(b"0123456789abcdef"[low]));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_budget_rejects_an_oversized_snapshot_before_serialize() {
        let pages = i64::try_from(MAX_EXPORT_BYTES / 1024 + 1).expect("page count fits i64");
        assert!(matches!(
            check_page_byte_budget(pages, 1024, MAX_EXPORT_BYTES),
            Err(StorageError::ExportTooLarge)
        ));
        assert!(matches!(
            check_page_byte_budget(1025, 4096, 4 * 1024 * 1024),
            Err(StorageError::ExportTooLarge)
        ));
    }

    #[test]
    fn combined_archive_limit_is_checked_without_large_buffers() {
        let maximum_main = MAX_EXPORT_BYTES;
        let maximum_outbox =
            usize::try_from(outbox::MAX_OUTBOX_DATABASE_BYTES).expect("Outbox limit fits usize");
        let maximum_total =
            check_pair_backup_size(maximum_main, maximum_outbox, PAIR_BACKUP_MANIFEST_MAX_BYTES)
                .expect("approved components fit the combined archive cap");
        assert_eq!(maximum_total, MAX_PAIR_BACKUP_ARCHIVE_BYTES);
        assert!(matches!(
            check_pair_backup_size(maximum_main + 1, 0, 0),
            Err(StorageError::ExportTooLarge)
        ));
        assert!(matches!(
            check_pair_backup_size(0, maximum_outbox + 1, 0),
            Err(StorageError::ExportTooLarge)
        ));
        assert!(matches!(
            check_pair_backup_size(0, 0, PAIR_BACKUP_MANIFEST_MAX_BYTES + 1),
            Err(StorageError::ExportTooLarge)
        ));
    }

    #[test]
    fn oversized_archive_header_is_rejected_before_payload_allocation() {
        let mut archive = [0_u8; PAIR_BACKUP_ARCHIVE_HEADER_BYTES];
        archive[..PAIR_BACKUP_ARCHIVE_MAGIC.len()].copy_from_slice(PAIR_BACKUP_ARCHIVE_MAGIC);
        archive[8..16].copy_from_slice(&0_u64.to_be_bytes());
        archive[16..24]
            .copy_from_slice(&(u64::try_from(MAX_EXPORT_BYTES).unwrap() + 1).to_be_bytes());
        archive[24..32].copy_from_slice(&0_u64.to_be_bytes());
        assert!(matches!(
            ReadingPairBackup::from_archive_bytes(&archive),
            Err(StorageError::ExportTooLarge)
        ));
    }

    #[test]
    fn oversized_manifest_part_is_rejected_before_json_decode() {
        let oversized_manifest = vec![0_u8; PAIR_BACKUP_MANIFEST_MAX_BYTES + 1];
        assert!(matches!(
            ReadingPairBackup::from_parts(&oversized_manifest, Vec::new(), Vec::new()),
            Err(StorageError::ExportTooLarge)
        ));
    }
}
