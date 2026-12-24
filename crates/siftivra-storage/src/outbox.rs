//! Independent, explicitly provisioned reading-intent queue. No UI or
//! target database writes occur here. Caller supplies the trusted pairing
//! identity; target-side pairing and apply/receipt are a subsequent slice.
use super::{MAX_ARTICLE_KEY_LENGTH, MAX_SCOPE_LENGTH, ReadingStatus, StorageScope, valid_text};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use std::{fs, path::Path, time::Duration};

pub const OUTBOX_MAX_PENDING: usize = 256;
pub const OUTBOX_MAX_PAYLOAD_BYTES: usize = 512 * 1024;
const MAX_DB_PAGES: i64 = 4096;
pub const OUTBOX_SCHEMA_VERSION: i64 = 1;
const SCHEMA: &str = "
CREATE TABLE outbox_meta (
 singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 schema_version INTEGER NOT NULL, origin TEXT NOT NULL, epoch TEXT NOT NULL,
 account_scope TEXT NOT NULL, profile TEXT NOT NULL, next_revision INTEGER NOT NULL CHECK(next_revision>0)
);
CREATE TABLE outbox_pending (
 node_scope TEXT NOT NULL, article_key TEXT NOT NULL,
 status TEXT NOT NULL CHECK(status IN ('read','saved','hidden','unread')),
 updated_at_ms INTEGER NOT NULL CHECK(updated_at_ms>=0),
 revision INTEGER NOT NULL UNIQUE CHECK(revision>0),
 PRIMARY KEY(node_scope,article_key)
);";

#[derive(Debug)]
pub enum OutboxError {
    Sqlite(rusqlite::Error),
    Io(std::io::Error),
    InvalidIdentity,
    InvalidIntent,
    InvalidPath,
    PairingMismatch,
    UnsupportedSchema,
    InvalidQueue,
    Capacity,
    SequenceExhausted,
    /// COMMIT returned an error; caller must reopen and reconcile.
    CommitUnknown(rusqlite::Error),
}
impl From<rusqlite::Error> for OutboxError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sqlite(value)
    }
}
impl From<std::io::Error> for OutboxError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutboxIdentity {
    origin: String,
    epoch: String,
    account_scope: String,
    profile: String,
}
impl OutboxIdentity {
    pub fn new(
        origin: &str,
        epoch: &str,
        account_scope: &str,
        profile: &str,
    ) -> Result<Self, OutboxError> {
        if ![origin, epoch, account_scope, profile]
            .into_iter()
            .all(|v| valid_text(v, MAX_SCOPE_LENGTH))
        {
            return Err(OutboxError::InvalidIdentity);
        }
        Ok(Self {
            origin: origin.into(),
            epoch: epoch.into(),
            account_scope: account_scope.into(),
            profile: profile.into(),
        })
    }
    pub fn origin(&self) -> &str {
        &self.origin
    }
    pub fn epoch(&self) -> &str {
        &self.epoch
    }
    pub fn account_scope(&self) -> &str {
        &self.account_scope
    }
    pub fn profile(&self) -> &str {
        &self.profile
    }
}

/// Immutable envelope. Operation identity is (origin, epoch, revision).
/// The persistent revision is allocated in the same transaction as admission.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingIntent {
    identity: OutboxIdentity,
    node_scope: String,
    article_key: String,
    status: ReadingStatus,
    updated_at_ms: i64,
    revision: i64,
}
impl ReadingIntent {
    pub fn schema_version(&self) -> i64 {
        OUTBOX_SCHEMA_VERSION
    }
    pub fn identity(&self) -> &OutboxIdentity {
        &self.identity
    }
    pub fn node_scope(&self) -> &str {
        &self.node_scope
    }
    pub fn article_key(&self) -> &str {
        &self.article_key
    }
    pub fn status(&self) -> ReadingStatus {
        self.status
    }
    pub fn updated_at_ms(&self) -> i64 {
        self.updated_at_ms
    }
    pub fn revision(&self) -> i64 {
        self.revision
    }
}

pub struct ReadingOutbox {
    connection: Connection,
    identity: OutboxIdentity,
}
fn status_text(status: ReadingStatus) -> &'static str {
    status.as_stored().unwrap_or("unread")
}
fn parse_status(s: &str) -> Result<ReadingStatus, OutboxError> {
    if s == "unread" {
        Ok(ReadingStatus::Unread)
    } else {
        ReadingStatus::from_stored(s).ok_or(OutboxError::InvalidQueue)
    }
}
fn check_existing_file(path: &Path) -> Result<(), OutboxError> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(OutboxError::InvalidPath);
    }
    Ok(())
}
fn connect(path: &Path) -> Result<Connection, OutboxError> {
    check_existing_file(path)?;
    for suffix in ["-journal", "-wal", "-shm"] {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        match fs::symlink_metadata(Path::new(&name)) {
            Ok(meta) if !meta.file_type().is_file() => return Err(OutboxError::InvalidPath),
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
    }
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    connection.busy_timeout(Duration::from_millis(250))?;
    Ok(connection)
}
fn journal_and_bounds(c: &Connection) -> Result<(), OutboxError> {
    // DELETE avoids an unbounded retained WAL; the page count is a main-file
    // limit, not a filesystem quota for journals or other processes.
    c.pragma_update(None, "journal_mode", "DELETE")?;
    c.pragma_update(None, "synchronous", "FULL")?;
    c.pragma_update(None, "max_page_count", MAX_DB_PAGES)?;
    Ok(())
}
fn validate_meta(c: &Connection, expected: &OutboxIdentity) -> Result<i64, OutboxError> {
    let meta=c.query_row("SELECT schema_version,origin,epoch,account_scope,profile,next_revision FROM outbox_meta WHERE singleton=1",[],|r|Ok((r.get::<_,i64>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,String>(3)?,r.get::<_,String>(4)?,r.get::<_,i64>(5)?))).optional()?.ok_or(OutboxError::InvalidQueue)?;
    if meta.0 != OUTBOX_SCHEMA_VERSION {
        return Err(OutboxError::UnsupportedSchema);
    }
    if (
        meta.1.as_str(),
        meta.2.as_str(),
        meta.3.as_str(),
        meta.4.as_str(),
    ) != (
        expected.origin(),
        expected.epoch(),
        expected.account_scope(),
        expected.profile(),
    ) {
        return Err(OutboxError::PairingMismatch);
    }
    if meta.5 < 1 {
        return Err(OutboxError::InvalidQueue);
    }
    Ok(meta.5)
}
fn usage(c: &Connection) -> Result<(usize, usize), OutboxError> {
    // Count payload bytes, including a fixed allowance per envelope and
    // the bounded identity fields (charged separately at admission below).
    let (n,b):(i64,i64)=c.query_row("SELECT count(*), coalesce(sum(length(CAST(node_scope AS BLOB))+length(CAST(article_key AS BLOB))+32),0) FROM outbox_pending",[],|r|Ok((r.get(0)?,r.get(1)?)))?;
    Ok((
        usize::try_from(n).map_err(|_| OutboxError::InvalidQueue)?,
        usize::try_from(b).map_err(|_| OutboxError::InvalidQueue)?,
    ))
}
impl ReadingOutbox {
    /// Provision only a new file in a trusted, app-owned profile directory.
    /// Never overwrite or silently recreate an existing/missing paired queue.
    /// Initialization failure leaves the file for explicit reconciliation.
    pub fn create(path: &Path, identity: OutboxIdentity) -> Result<Self, OutboxError> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .ok_or(OutboxError::InvalidPath)?;
        if !fs::symlink_metadata(parent)?.file_type().is_dir() {
            return Err(OutboxError::InvalidPath);
        }
        for suffix in ["-journal", "-wal", "-shm"] {
            let mut name = path.as_os_str().to_os_string();
            name.push(suffix);
            match fs::symlink_metadata(Path::new(&name)) {
                Ok(_) => return Err(OutboxError::InvalidPath),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(path)?.sync_all()?;
        let mut connection = connect(path)?;
        connection.pragma_update(None, "page_size", 4096)?;
        journal_and_bounds(&connection)?;
        let tx = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO outbox_meta VALUES(1,?1,?2,?3,?4,?5,1)",
            params![
                OUTBOX_SCHEMA_VERSION,
                identity.origin,
                identity.epoch,
                identity.account_scope,
                identity.profile
            ],
        )?;
        tx.commit().map_err(OutboxError::CommitUnknown)?;
        #[cfg(unix)]
        fs::File::open(parent)?.sync_all()?;
        Ok(Self {
            connection,
            identity,
        })
    }

    /// Opening never creates a queue. The expected identity must come from
    /// trusted pairing metadata, not the untrusted queue being opened.
    pub fn open(path: &Path, identity: OutboxIdentity) -> Result<Self, OutboxError> {
        let connection = connect(path)?;
        validate_meta(&connection, &identity)?;
        let pages: i64 = connection.pragma_query_value(None, "page_count", |r| r.get(0))?;
        let size: i64 = connection.pragma_query_value(None, "page_size", |r| r.get(0))?;
        if pages > MAX_DB_PAGES || size != 4096 {
            return Err(OutboxError::InvalidQueue);
        }
        let check: String = connection.pragma_query_value(None, "quick_check", |r| r.get(0))?;
        if check != "ok" {
            return Err(OutboxError::InvalidQueue);
        }
        let result = Self {
            connection,
            identity,
        };
        result.pending()?;
        journal_and_bounds(&result.connection)?;
        Ok(result)
    }

    /// Transactional admission. A successful response means the latest intent
    /// and its sequence were committed; a failed commit is explicitly unknown.
    pub fn admit(
        &mut self,
        scope: &StorageScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> Result<ReadingIntent, OutboxError> {
        if !scope.valid()
            || scope.account_scope != self.identity.account_scope
            || scope.profile != self.identity.profile
            || !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH)
            || updated_at_ms < 0
        {
            return Err(OutboxError::InvalidIntent);
        }
        let t = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision = validate_meta(&t, &self.identity)?;
        let next = revision
            .checked_add(1)
            .ok_or(OutboxError::SequenceExhausted)?;
        let (n, b) = usage(&t)?;
        let exists: bool = t.query_row(
            "SELECT EXISTS(SELECT 1 FROM outbox_pending WHERE node_scope=?1 AND article_key=?2)",
            params![scope.node_scope, article_key],
            |r| r.get(0),
        )?;
        let charge = scope.node_scope.len() + article_key.len() + 32;
        let identity_bytes = self.identity.origin.len()
            + self.identity.epoch.len()
            + self.identity.account_scope.len()
            + self.identity.profile.len();
        let count = n + usize::from(!exists);
        let bytes = b + if exists { 0 } else { charge };
        if count > OUTBOX_MAX_PENDING || bytes + count * identity_bytes > OUTBOX_MAX_PAYLOAD_BYTES {
            return Err(OutboxError::Capacity);
        }
        t.execute(
            "UPDATE outbox_meta SET next_revision=?1 WHERE singleton=1",
            [next],
        )?;
        t.execute("INSERT INTO outbox_pending VALUES(?1,?2,?3,?4,?5) ON CONFLICT(node_scope,article_key) DO UPDATE SET status=excluded.status,updated_at_ms=excluded.updated_at_ms,revision=excluded.revision",params![scope.node_scope,article_key,status_text(status),updated_at_ms,revision])?;
        t.commit().map_err(OutboxError::CommitUnknown)?;
        Ok(ReadingIntent {
            identity: self.identity.clone(),
            node_scope: scope.node_scope.clone(),
            article_key: article_key.into(),
            status,
            updated_at_ms,
            revision,
        })
    }

    /// Bounded, validated recovery snapshot in persistent revision order.
    pub fn pending(&self) -> Result<Vec<ReadingIntent>, OutboxError> {
        let tx = self.connection.unchecked_transaction()?;
        let next = validate_meta(&tx, &self.identity)?;
        let (n, b) = usage(&tx)?;
        let identity_bytes = self.identity.origin.len()
            + self.identity.epoch.len()
            + self.identity.account_scope.len()
            + self.identity.profile.len();
        if n > OUTBOX_MAX_PENDING || b + n * identity_bytes > OUTBOX_MAX_PAYLOAD_BYTES {
            return Err(OutboxError::InvalidQueue);
        }
        let mut stmt=tx.prepare("SELECT node_scope,article_key,status,updated_at_ms,revision FROM outbox_pending ORDER BY revision LIMIT 257")?;
        let mut rows = stmt.query([])?;
        let mut result = Vec::new();
        while let Some(r) = rows.next()? {
            let (node, article, status, ms, rev): (String, String, String, i64, i64) =
                (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
            if !valid_text(&node, MAX_SCOPE_LENGTH)
                || !valid_text(&article, MAX_ARTICLE_KEY_LENGTH)
                || ms < 0
                || rev < 1
                || rev >= next
            {
                return Err(OutboxError::InvalidQueue);
            }
            result.push(ReadingIntent {
                identity: self.identity.clone(),
                node_scope: node,
                article_key: article,
                status: parse_status(&status)?,
                updated_at_ms: ms,
                revision: rev,
            });
        }
        if result.len() != n {
            return Err(OutboxError::InvalidQueue);
        }
        Ok(result)
    }

    /// Only call after durable target receipt is verified. It cannot clear a
    /// newer intent or another profile. Target receipt integration is not yet
    /// implemented; this method is not wired to any production worker.
    pub fn acknowledge(&mut self, intent: &ReadingIntent) -> Result<bool, OutboxError> {
        if intent.identity != self.identity {
            return Err(OutboxError::PairingMismatch);
        }
        let t = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        validate_meta(&t, &self.identity)?;
        let changed=t.execute("DELETE FROM outbox_pending WHERE node_scope=?1 AND article_key=?2 AND status=?3 AND updated_at_ms=?4 AND revision=?5",params![intent.node_scope,intent.article_key,status_text(intent.status),intent.updated_at_ms,intent.revision])?;
        t.commit().map_err(OutboxError::CommitUnknown)?;
        Ok(changed == 1)
    }
}
