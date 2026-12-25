use std::{fs::OpenOptions, path::Path, time::Duration};

use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension, TransactionBehavior, params};
use siftivra_core::vnext::{CanonicalArticleUrl, ReaderDecisions, ReadingDecision};
use uuid::Uuid;

const APPLICATION_ID: i32 = 0x5346_5231; // SFR1, experimental store.
const SCHEMA_VERSION: i32 = 1;
const SCHEMA: &str = r"
CREATE TABLE articles (
    identity_version INTEGER NOT NULL CHECK(identity_version = 1),
    digest BLOB NOT NULL CHECK(length(digest) = 32),
    canonical_url TEXT NOT NULL CHECK(length(CAST(canonical_url AS BLOB)) BETWEEN 1 AND 4096),
    PRIMARY KEY(identity_version,digest)
) STRICT, WITHOUT ROWID;
CREATE TABLE decisions (
    scope BLOB NOT NULL CHECK(length(scope) = 80),
    identity_version INTEGER NOT NULL,
    digest BLOB NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    read_at INTEGER CHECK(read_at >= 0),
    saved_at INTEGER CHECK(saved_at >= 0),
    later_at INTEGER CHECK(later_at >= 0),
    hidden_at INTEGER CHECK(hidden_at >= 0),
    PRIMARY KEY(scope,identity_version,digest),
    FOREIGN KEY(identity_version,digest) REFERENCES articles(identity_version,digest)
) STRICT, WITHOUT ROWID;
CREATE TABLE receipts (
    operation_id BLOB PRIMARY KEY NOT NULL CHECK(length(operation_id) = 16),
    scope BLOB NOT NULL CHECK(length(scope) = 80),
    identity_version INTEGER NOT NULL,
    digest BLOB NOT NULL,
    field INTEGER NOT NULL CHECK(field BETWEEN 1 AND 4),
    value_ms INTEGER CHECK(value_ms >= 0),
    expected_revision INTEGER NOT NULL CHECK(expected_revision >= 0),
    applied_revision INTEGER NOT NULL CHECK(applied_revision > 0),
    CHECK(applied_revision = expected_revision + 1),
    FOREIGN KEY(scope,identity_version,digest)
      REFERENCES decisions(scope,identity_version,digest)
) STRICT, WITHOUT ROWID;
";

/// Fixed-size, independently supplied synthetic scope identifiers. No
/// endpoint/account lookup, authentication, or implicit default scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Scope {
    endpoint: Uuid,
    node: Uuid,
    account: Uuid,
    profile: Uuid,
    namespace: Uuid,
}

impl Scope {
    fn key(self) -> [u8; 80] {
        let mut key = [0; 80];
        for (chunk, id) in key.as_chunks_mut::<16>().0.iter_mut().zip([
            self.endpoint,
            self.node,
            self.account,
            self.profile,
            self.namespace,
        ]) {
            chunk.copy_from_slice(id.as_bytes());
        }
        key
    }
}

#[derive(Clone)]
struct Command {
    operation_id: Uuid,
    scope: Scope,
    article: CanonicalArticleUrl,
    expected_revision: u64,
    decision: ReadingDecision,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct State {
    revision: u64,
    decisions: ReaderDecisions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Receipt {
    operation_id: Uuid,
    revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Outcome {
    Committed(Receipt),
    Replayed(Receipt),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Failure {
    InvalidInput,
    WrongStore,
    Io,
    Busy,
    Full,
    Database,
    IdentityCollision,
    OperationConflict,
    RevisionConflict,
    /// Commit was attempted, or the acknowledgement was lost. Reopen and
    /// retry the same exact command rather than inventing a new operation ID.
    CommitUnknown,
    InjectedBeforeCommit,
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        // Do not expose SQL contents or URL values in errors.
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::DiskFull) => Self::Full,
            _ => Self::Database,
        }
    }
}

type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Phase {
    BeforeCommit,
    AfterCommitBeforeAck,
}

struct Store {
    connection: Connection,
}

fn timestamp(value: Option<u64>) -> Result<Option<i64>> {
    value
        .map(|value| i64::try_from(value).map_err(|_| Failure::InvalidInput))
        .transpose()
}

fn decode(value: Option<i64>) -> rusqlite::Result<Option<u64>> {
    value
        .map(|value| {
            u64::try_from(value).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, value))
        })
        .transpose()
}

fn payload(decision: ReadingDecision) -> Result<(i64, Option<i64>)> {
    let (field, value) = match decision {
        ReadingDecision::Read(value) => (1, value),
        ReadingDecision::Saved(value) => (2, value),
        ReadingDecision::Later(value) => (3, value),
        ReadingDecision::Hidden(value) => (4, value),
    };
    Ok((field, timestamp(value)?))
}

fn check_article(connection: &Connection, article: &CanonicalArticleUrl) -> Result<bool> {
    let identity = article.identity();
    let existing: Option<String> = connection
        .query_row(
            "SELECT canonical_url FROM articles WHERE identity_version=?1 AND digest=?2",
            params![identity.version() as u8, identity.digest().as_slice()],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(value) if value != article.as_str() => Err(Failure::IdentityCollision),
        Some(_) => Ok(true),
        None => Ok(false),
    }
}

fn select_state(
    connection: &Connection,
    scope: &[u8],
    article: &CanonicalArticleUrl,
) -> Result<State> {
    let identity = article.identity();
    Ok(connection
        .query_row(
            "SELECT revision,read_at,saved_at,later_at,hidden_at FROM decisions
             WHERE scope=?1 AND identity_version=?2 AND digest=?3",
            params![
                scope,
                identity.version() as u8,
                identity.digest().as_slice()
            ],
            |row| {
                let revision: i64 = row.get(0)?;
                Ok(State {
                    revision: u64::try_from(revision)
                        .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, revision))?,
                    decisions: ReaderDecisions {
                        read_at_ms: decode(row.get(1)?)?,
                        saved_at_ms: decode(row.get(2)?)?,
                        later_at_ms: decode(row.get(3)?)?,
                        hidden_at_ms: decode(row.get(4)?)?,
                    },
                })
            },
        )
        .optional()?
        .unwrap_or_default())
}

#[derive(Debug, Eq, PartialEq)]
struct ReceiptPayload {
    scope: Vec<u8>,
    version: i64,
    digest: Vec<u8>,
    field: i64,
    value: Option<i64>,
    expected_revision: i64,
    applied_revision: i64,
}

impl Store {
    // Called only with synthetic paths in the test suite. Exclusively
    // create the fixture; never open an existing file for initialization.
    fn create(path: &Path) -> Result<Self> {
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|_| Failure::Io)?;
        let mut store = Self::connect(path)?;
        store.connection.pragma_update(None, "page_size", 1024)?;
        store.configure()?;
        let tx = store
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(SCHEMA)?;
        tx.pragma_update(None, "application_id", APPLICATION_ID)?;
        tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        tx.commit().map_err(|_| Failure::CommitUnknown)?;
        Ok(store)
    }

    fn connect(path: &Path) -> Result<Self> {
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        connection.busy_timeout(Duration::ZERO)?;
        Ok(Self { connection })
    }

    fn open_existing(path: &Path) -> Result<Self> {
        // No CREATE flag, no schema initialization or PRAGMA mutation before
        // checking this synthetic experiment's two version markers.
        let store = Self::connect(path)?;
        let id: i32 = store
            .connection
            .pragma_query_value(None, "application_id", |r| r.get(0))?;
        let version: i32 = store
            .connection
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        if id != APPLICATION_ID || version != SCHEMA_VERSION {
            return Err(Failure::WrongStore);
        }
        store.configure()?;
        Ok(store)
    }

    fn configure(&self) -> Result<()> {
        let mode: String = self
            .connection
            .query_row("PRAGMA journal_mode=WAL", [], |r| r.get(0))?;
        if mode != "wal" {
            return Err(Failure::WrongStore);
        }
        self.connection.pragma_update(None, "synchronous", "FULL")?;
        self.connection.pragma_update(None, "foreign_keys", true)?;
        Ok(())
    }

    fn state(&self, scope: Scope, article: &CanonicalArticleUrl) -> Result<State> {
        check_article(&self.connection, article)?;
        select_state(&self.connection, &scope.key(), article)
    }

    fn read_receipt(&self, operation_id: Uuid) -> Result<Option<Receipt>> {
        Ok(self
            .connection
            .query_row(
                "SELECT applied_revision FROM receipts WHERE operation_id=?1",
                [operation_id.as_bytes().as_slice()],
                |row| {
                    let revision: i64 = row.get(0)?;
                    Ok(Receipt {
                        operation_id,
                        revision: u64::try_from(revision)
                            .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, revision))?,
                    })
                },
            )
            .optional()?)
    }

    fn apply(&mut self, command: &Command) -> Result<Outcome> {
        self.apply_with_hook(command, |_| Ok(()))
    }

    fn apply_with_hook(
        &mut self,
        command: &Command,
        mut hook: impl FnMut(Phase) -> Result<()>,
    ) -> Result<Outcome> {
        let expected =
            i64::try_from(command.expected_revision).map_err(|_| Failure::InvalidInput)?;
        let applied = expected.checked_add(1).ok_or(Failure::InvalidInput)?;
        let (field, value) = payload(command.decision)?;
        let scope = command.scope.key();
        let identity = command.article.identity();
        let version = i64::from(identity.version() as u8);
        let digest = identity.digest().as_slice();
        let op = command.operation_id.as_bytes().as_slice();

        // Immediate acquires the writer reservation before reads. All
        // decision changes and the receipt are in the same SQLite transaction.
        let tx = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists = check_article(&tx, &command.article)?;
        let stored: Option<ReceiptPayload> = tx.query_row(
            "SELECT scope,identity_version,digest,field,value_ms,expected_revision,applied_revision
             FROM receipts WHERE operation_id=?1",
            [op],
            |r| Ok(ReceiptPayload {
                scope: r.get(0)?, version: r.get(1)?, digest: r.get(2)?, field: r.get(3)?,
                value: r.get(4)?, expected_revision: r.get(5)?, applied_revision: r.get(6)?,
            }),
        ).optional()?;
        let receipt = Receipt {
            operation_id: command.operation_id,
            revision: u64::try_from(applied).map_err(|_| Failure::InvalidInput)?,
        };
        if let Some(stored) = stored {
            if !exists
                || stored
                    != (ReceiptPayload {
                        scope: scope.to_vec(),
                        version,
                        digest: digest.to_vec(),
                        field,
                        value,
                        expected_revision: expected,
                        applied_revision: applied,
                    })
            {
                return Err(Failure::OperationConflict);
            }
            // Read-only replay returns the stored revision, not the current
            // state revision, and cannot reapply a stale decision.
            return Ok(Outcome::Replayed(receipt));
        }

        let mut state = select_state(&tx, &scope, &command.article)?;
        if state.revision != command.expected_revision {
            return Err(Failure::RevisionConflict);
        }
        if !exists {
            tx.execute(
                "INSERT INTO articles(identity_version,digest,canonical_url) VALUES(?1,?2,?3)",
                params![version, digest, command.article.as_str()],
            )?;
        }
        state.decisions.apply(command.decision);
        let d = state.decisions;
        tx.execute(
            "INSERT INTO decisions(scope,identity_version,digest,revision,read_at,saved_at,later_at,hidden_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(scope,identity_version,digest) DO UPDATE SET
             revision=excluded.revision,read_at=excluded.read_at,saved_at=excluded.saved_at,
             later_at=excluded.later_at,hidden_at=excluded.hidden_at",
            params![
                scope.as_slice(), version, digest, applied, timestamp(d.read_at_ms)?,
                timestamp(d.saved_at_ms)?, timestamp(d.later_at_ms)?, timestamp(d.hidden_at_ms)?,
            ],
        )?;
        tx.execute(
            "INSERT INTO receipts(operation_id,scope,identity_version,digest,field,value_ms,expected_revision,applied_revision)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![op, scope.as_slice(), version, digest, field, value, expected, applied],
        )?;
        hook(Phase::BeforeCommit)?;
        // Any SQLite commit error is deliberately unknown, not a durable
        // acknowledgement. On recovery query/replay the exact operation.
        tx.commit().map_err(|_| Failure::CommitUnknown)?;
        hook(Phase::AfterCommitBeforeAck).map_err(|_| Failure::CommitUnknown)?;
        Ok(Outcome::Committed(receipt))
    }
}

mod tests;
