"""Synthetic SQLite namespace/restart probe. No production database access.

Input URLs are already canonical, fixed Rust domain test vectors. This is not
the production storage adapter, legacy Outbox replay or a schema migration.
"""
import hashlib
import pathlib
import sqlite3
import tempfile
import unittest


DOMAIN = b"siftivra:article:url:v1\0"
SCOPE_A = ("node-a", "local", "default")
SCOPE_B = ("node-b", "local", "default")
URL_A = "https://example.test/release"
URL_B = "https://example.test/other"


def identity(url):
    return 1, hashlib.sha256(DOMAIN + url.encode("utf-8")).digest()


SCHEMA = """
PRAGMA foreign_keys = ON;
CREATE TABLE article (
    version INTEGER NOT NULL CHECK (version = 1),
    digest BLOB NOT NULL CHECK (length(digest) = 32),
    canonical_url TEXT NOT NULL,
    PRIMARY KEY (version, digest)
) STRICT;
CREATE TABLE reading (
    node TEXT NOT NULL, account TEXT NOT NULL, profile TEXT NOT NULL,
    version INTEGER NOT NULL, digest BLOB NOT NULL,
    saved_at_ms INTEGER,
    PRIMARY KEY (node, account, profile, version, digest),
    FOREIGN KEY (version, digest) REFERENCES article(version, digest)
) STRICT;
"""


def register_article(db, url, key):
    db.execute("INSERT OR IGNORE INTO article VALUES (?, ?, ?)", (*key, url))
    row = db.execute(
        "SELECT canonical_url FROM article WHERE version = ? AND digest = ?", key
    ).fetchone()
    if row != (url,):
        raise ValueError("identity collision or mismatched canonical URL")


def save(db, scope, url, at_ms):
    key = identity(url)
    with db:
        register_article(db, url, key)
        db.execute(
            "INSERT INTO reading VALUES (?, ?, ?, ?, ?, ?) "
            "ON CONFLICT(node, account, profile, version, digest) "
            "DO UPDATE SET saved_at_ms = excluded.saved_at_ms",
            (*scope, *key, at_ms),
        )


def status(db, scope, url):
    row = db.execute(
        "SELECT saved_at_ms FROM reading "
        "WHERE node = ? AND account = ? AND profile = ? AND version = ? AND digest = ?",
        (*scope, *identity(url)),
    ).fetchone()
    return None if row is None else row[0]


class IdentityNamespaceTests(unittest.TestCase):
    def test_versioned_digest_matches_rust_vector(self):
        self.assertEqual(
            identity(URL_A)[1].hex(),
            "8a773d527ab4c400634d48700695aa87f8ab4d03292e850463429244f7932845",
        )

    def test_reopen_preserves_same_url_without_id_or_scope_crosstalk(self):
        with tempfile.TemporaryDirectory() as temp:
            db_path = pathlib.Path(temp) / "new-reading.sqlite"
            db = sqlite3.connect(db_path)
            db.executescript(SCHEMA)
            # Feed and History transport IDs are intentionally different.
            observations = {"feed-id": URL_A, "history-id": URL_A}
            save(db, SCOPE_A, observations["feed-id"], 123)
            self.assertEqual(status(db, SCOPE_A, observations["history-id"]), 123)
            db.close()
            # A reused service ID may later refer to another article.
            observations["feed-id"] = URL_B
            db = sqlite3.connect(db_path)
            try:
                self.assertIsNone(status(db, SCOPE_A, observations["feed-id"]))
                self.assertEqual(status(db, SCOPE_A, observations["history-id"]), 123)
                self.assertIsNone(status(db, SCOPE_B, URL_A))
                self.assertEqual(db.execute("PRAGMA quick_check").fetchone(), ("ok",))
            finally:
                db.close()

    def test_same_digest_with_different_url_is_rejected(self):
        db = sqlite3.connect(":memory:")
        try:
            db.executescript(SCHEMA)
            key = identity(URL_A)
            with db:
                register_article(db, URL_A, key)
            with self.assertRaises(ValueError), db:
                register_article(db, URL_B, key)
            self.assertEqual(db.execute("SELECT canonical_url FROM article").fetchall(), [(URL_A,)])
        finally:
            db.close()

    def test_old_database_and_outbox_are_byte_unchanged(self):
        with tempfile.TemporaryDirectory() as temp:
            root = pathlib.Path(temp)
            old_path = root / "legacy.sqlite"
            outbox_path = root / "legacy-outbox.sqlite"
            # Deliberately use a legacy text ID equal to the new digest spelling.
            for path, table in [(old_path, "reading"), (outbox_path, "pending")]:
                db = sqlite3.connect(path)
                db.execute(f"CREATE TABLE {table}(article_key TEXT, state TEXT)")
                db.execute(f"INSERT INTO {table} VALUES (?, ?)", (identity(URL_A)[1].hex(), "saved"))
                db.commit()
                db.close()
            before = {path: hashlib.sha256(path.read_bytes()).digest() for path in (old_path, outbox_path)}
            new_path = root / "vnext.sqlite"
            db = sqlite3.connect(new_path)
            try:
                db.executescript(SCHEMA)
                self.assertIsNone(status(db, SCOPE_A, URL_A))
                save(db, SCOPE_A, URL_A, 777)
            finally:
                db.close()
            self.assertEqual(
                before,
                {path: hashlib.sha256(path.read_bytes()).digest() for path in before},
            )


if __name__ == "__main__":
    unittest.main()
