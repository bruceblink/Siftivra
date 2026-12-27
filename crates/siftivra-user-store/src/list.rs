//! Bounded, scope-specific lists of saved, later, and hidden article URLs.

use rusqlite::params;
use siftivra_core::vnext::{CanonicalArticleUrl, ReaderDecisions};

use crate::{ReadingScope, ReadingState, ReadingStore, ReadingStoreError};

pub const MAX_READING_LIST_PAGE: usize = 100;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ReadingListKind {
    Saved,
    Hidden,
    Later,
}

impl ReadingListKind {
    fn code(self) -> i64 {
        match self {
            Self::Saved => 1,
            Self::Hidden => 2,
            Self::Later => 3,
        }
    }
}

/// A continuation for one scope and list kind. Pass it back unchanged.
#[derive(Clone, Eq, PartialEq)]
pub struct ReadingListCursor {
    scope: Vec<u8>,
    kind: ReadingListKind,
    time: i64,
    version: i64,
    digest: Vec<u8>,
}

impl std::fmt::Debug for ReadingListCursor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("ReadingListCursor(<redacted>)")
    }
}

/// Stored articles have a canonical URL, which can serve as a display title.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingListEntry {
    pub article: CanonicalArticleUrl,
    pub state: ReadingState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingListPage {
    pub entries: Vec<ReadingListEntry>,
    pub next: Option<ReadingListCursor>,
}

struct Row {
    url: Option<String>,
    version: i64,
    digest: Vec<u8>,
    revision: i64,
    read: Option<i64>,
    saved: Option<i64>,
    later: Option<i64>,
    hidden: Option<i64>,
    time: i64,
}

impl ReadingStore {
    /// Returns a bounded page ordered by decision time, then article identity.
    /// A cursor from another scope or kind is rejected. Invalid rows fail the
    /// page without advancing the caller's cursor.
    pub fn list(
        &self,
        scope: &ReadingScope,
        kind: ReadingListKind,
        cursor: Option<&ReadingListCursor>,
        limit: usize,
    ) -> Result<ReadingListPage, ReadingStoreError> {
        if !(1..=MAX_READING_LIST_PAGE).contains(&limit) {
            return Err(ReadingStoreError::InvalidCommand);
        }
        let scope_key = scope.key();
        if cursor.is_some_and(|cursor| cursor.scope != scope_key || cursor.kind != kind) {
            return Err(ReadingStoreError::InvalidCommand);
        }
        if scope.requires_v2() {
            let version: i32 = self
                .connection
                .pragma_query_value(None, "user_version", |row| row.get(0))?;
            if version == crate::schema::PREVIOUS_VERSION {
                return Err(ReadingStoreError::InvalidScope);
            }
        }
        let mut query = self.connection.prepare(
            "SELECT a.canonical_url, d.identity_version, d.digest, d.revision,
                    d.read_at, d.saved_at, d.later_at, d.hidden_at,
                    CASE ?2 WHEN 1 THEN d.saved_at WHEN 2 THEN d.hidden_at
                            WHEN 3 THEN d.later_at END AS list_time
             FROM decisions d LEFT JOIN articles a
               ON a.identity_version=d.identity_version AND a.digest=d.digest
             WHERE d.scope=?1 AND list_time IS NOT NULL
               AND (?3 IS NULL OR list_time < ?3 OR
                    (list_time = ?3 AND (d.identity_version > ?4 OR
                     (d.identity_version = ?4 AND d.digest > ?5))))
             ORDER BY list_time DESC, d.identity_version, d.digest LIMIT ?6",
        )?;
        let mut rows = query.query(params![
            scope_key,
            kind.code(),
            cursor.map(|c| c.time),
            cursor.map(|c| c.version),
            cursor.map(|c| c.digest.as_slice()),
            (limit + 1) as i64,
        ])?;
        let mut entries = Vec::with_capacity(limit);
        let mut last = None;
        let mut has_more = false;
        while let Some(row) = rows.next()? {
            let row = Row {
                url: row.get(0)?,
                version: row.get(1)?,
                digest: row.get(2)?,
                revision: row.get(3)?,
                read: row.get(4)?,
                saved: row.get(5)?,
                later: row.get(6)?,
                hidden: row.get(7)?,
                time: row.get(8)?,
            };
            let entry = row.entry()?;
            if entries.len() == limit {
                has_more = true;
                break;
            }
            last = Some(ReadingListCursor {
                scope: scope_key.clone(),
                kind,
                time: row.time,
                version: row.version,
                digest: row.digest,
            });
            entries.push(entry);
        }
        Ok(ReadingListPage {
            entries,
            next: if has_more { last } else { None },
        })
    }
}

impl Row {
    fn entry(&self) -> Result<ReadingListEntry, ReadingStoreError> {
        let article = self
            .url
            .as_deref()
            .and_then(|url| CanonicalArticleUrl::parse(url).ok())
            .ok_or(ReadingStoreError::Database)?;
        let identity = article.identity();
        if i64::from(identity.version() as u8) != self.version
            || identity.digest().as_slice() != self.digest
            || self.url.as_deref() != Some(article.as_str())
            || self.revision <= 0
            || self.time < 0
        {
            return Err(ReadingStoreError::IdentityMismatch);
        }
        let timestamp = |value: Option<i64>| {
            value
                .map(u64::try_from)
                .transpose()
                .map_err(|_| ReadingStoreError::Database)
        };
        Ok(ReadingListEntry {
            article,
            state: ReadingState {
                revision: self.revision as u64,
                decisions: ReaderDecisions {
                    read_at_ms: timestamp(self.read)?,
                    saved_at_ms: timestamp(self.saved)?,
                    later_at_ms: timestamp(self.later)?,
                    hidden_at_ms: timestamp(self.hidden)?,
                },
            },
        })
    }
}

#[cfg(test)]
mod tests;
