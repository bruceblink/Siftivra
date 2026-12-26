//! Independent local user store for URL based reading decisions.
//!
//! A caller supplies the private profile directory and validated scope. The
//! store owns one SQLite connection. Cache and legacy stores have separate
//! lifecycles and must never be passed as this store's profile.
#![forbid(unsafe_code)]

mod list;
mod model;
mod profile;
mod schema;
mod snapshot;
mod transaction;
mod writer;

pub use list::{
    MAX_READING_LIST_PAGE, ReadingListCursor, ReadingListEntry, ReadingListKind, ReadingListPage,
};
pub use model::{ReadingCommand, ReadingOutcome, ReadingReceipt, ReadingScope, ReadingState};
pub use writer::{
    ReadingProfile, ReadingTaskId, ReadingWriter, ReadingWriterDeferred, ReadingWriterError,
    ReadingWriterEvent, ReadingWriterReap, ReadingWriterResult, reap_deferred_reading_writer,
};

use rusqlite::{Connection, ErrorCode};

/// The only database file used in a new reading profile.
pub const READING_DB_FILE: &str = "reading-url-v1.sqlite3";

/// Errors intentionally omit paths, URLs, scope values and SQL contents.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingStoreError {
    InvalidScope,
    InvalidCommand,
    AlreadyExists,
    NotFound,
    WrongStore,
    Io,
    Busy,
    Full,
    Database,
    IdentityMismatch,
    OperationConflict,
    RevisionConflict,
    CommitUnknown,
    InvalidSnapshot,
    SnapshotTooLarge,
}

impl std::fmt::Display for ReadingStoreError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "reading store: {self:?}")
    }
}

impl std::error::Error for ReadingStoreError {}

impl From<rusqlite::Error> for ReadingStoreError {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => Self::Busy,
            Some(ErrorCode::DiskFull) => Self::Full,
            _ => Self::Database,
        }
    }
}

/// One connection to a separately created reading profile.
pub struct ReadingStore {
    pub(crate) connection: Connection,
}
