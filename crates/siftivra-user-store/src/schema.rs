//! Schema for the independent URL identity store.

pub(super) const APPLICATION_ID: i32 = 0x5352_5531; // SRU1
pub(super) const SCHEMA_VERSION: i32 = 2;
pub(super) const PREVIOUS_VERSION: i32 = 1;

pub(super) const ARTICLE_SCHEMA: &str = r#"
CREATE TABLE articles (
    identity_version INTEGER NOT NULL CHECK(identity_version = 1),
    digest BLOB NOT NULL CHECK(length(digest) = 32),
    canonical_url TEXT NOT NULL CHECK(length(CAST(canonical_url AS BLOB)) BETWEEN 1 AND 4096),
    PRIMARY KEY (identity_version, digest)
) STRICT, WITHOUT ROWID;
"#;

// The encoded scope contains five length prefixes, a 2048-byte endpoint,
// a node of up to 480 UTF-8 bytes and three 256-byte labels.
pub(super) const READING_SCHEMA: &str = r#"
CREATE TABLE decisions (
    scope BLOB NOT NULL CHECK(length(scope) BETWEEN 25 AND 3316),
    identity_version INTEGER NOT NULL,
    digest BLOB NOT NULL,
    revision INTEGER NOT NULL CHECK(revision > 0),
    read_at INTEGER CHECK(read_at >= 0),
    saved_at INTEGER CHECK(saved_at >= 0),
    later_at INTEGER CHECK(later_at >= 0),
    hidden_at INTEGER CHECK(hidden_at >= 0),
    PRIMARY KEY (scope, identity_version, digest),
    FOREIGN KEY (identity_version, digest) REFERENCES articles(identity_version, digest)
) STRICT, WITHOUT ROWID;

CREATE TABLE receipts (
    operation_id BLOB PRIMARY KEY NOT NULL CHECK(length(operation_id) = 16),
    scope BLOB NOT NULL,
    identity_version INTEGER NOT NULL,
    digest BLOB NOT NULL,
    field INTEGER NOT NULL CHECK(field BETWEEN 1 AND 4),
    value_ms INTEGER CHECK(value_ms >= 0),
    expected_revision INTEGER NOT NULL CHECK(expected_revision >= 0),
    applied_revision INTEGER NOT NULL CHECK(applied_revision > 0),
    CHECK(applied_revision = expected_revision + 1),
    FOREIGN KEY (scope, identity_version, digest)
        REFERENCES decisions(scope, identity_version, digest)
) STRICT, WITHOUT ROWID;
"#;
