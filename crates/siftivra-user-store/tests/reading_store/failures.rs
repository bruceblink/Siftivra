use rusqlite::{Connection, params};

use super::*;

#[test]
fn sqlite_writer_contention_does_not_acknowledge_or_change_state() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("busy");
    let operation = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(8)),
    );
    let blocker = Connection::open(database(&directory)).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert_eq!(store.apply(&operation), Err(ReadingStoreError::Busy));
    assert_eq!(store.receipt(&operation), Ok(None));
    assert_eq!(store.load(&scope(5), &article), Ok(ReadingState::default()));
    blocker.execute_batch("ROLLBACK").unwrap();
    assert_eq!(
        store.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );
}

#[test]
fn failed_receipt_insert_rolls_back_article_and_decision() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("rollback");
    let operation = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Later(Some(9)),
    );
    let fixture = Connection::open(database(&directory)).unwrap();
    fixture
        .execute_batch(
            "CREATE TRIGGER reject_receipt BEFORE INSERT ON receipts
         BEGIN SELECT RAISE(ABORT, 'synthetic receipt rejection'); END;",
        )
        .unwrap();
    assert_eq!(store.apply(&operation), Err(ReadingStoreError::Database));
    assert_eq!(store.receipt(&operation), Ok(None));
    assert_eq!(store.load(&scope(5), &article), Ok(ReadingState::default()));
    let article_count: i64 = fixture
        .query_row("SELECT count(*) FROM articles", [], |row| row.get(0))
        .unwrap();
    let decision_count: i64 = fixture
        .query_row("SELECT count(*) FROM decisions", [], |row| row.get(0))
        .unwrap();
    assert_eq!((article_count, decision_count), (0, 0));
    fixture
        .execute_batch("DROP TRIGGER reject_receipt")
        .unwrap();
    assert_eq!(
        store.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );
}

#[test]
fn failed_commit_is_unknown_and_can_be_checked_by_reopening() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("commit-failure");
    let operation = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Hidden(Some(10)),
    );
    let fixture = Connection::open(database(&directory)).unwrap();
    fixture.execute_batch(
        "CREATE TABLE test_parent (id INTEGER PRIMARY KEY);
         CREATE TABLE test_child (id INTEGER REFERENCES test_parent(id) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER reject_commit AFTER INSERT ON receipts
         BEGIN INSERT INTO test_child VALUES (1); END;"
    ).unwrap();
    assert_eq!(
        store.apply(&operation),
        Err(ReadingStoreError::CommitUnknown)
    );
    drop(store);
    fixture
        .execute_batch("DROP TRIGGER reject_commit; DROP TABLE test_child; DROP TABLE test_parent;")
        .unwrap();
    drop(fixture);
    let mut reopened = ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(reopened.receipt(&operation), Ok(None));
    assert_eq!(
        reopened.load(&scope(5), &article),
        Ok(ReadingState::default())
    );
    assert_eq!(
        reopened.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );
}

#[test]
fn a_stored_url_mismatch_cannot_inherit_a_digest_state() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("digest");
    let identity = article.identity();
    let fixture = Connection::open(database(&directory)).unwrap();
    fixture
        .execute(
            "INSERT INTO articles (identity_version, digest, canonical_url) VALUES (?1, ?2, ?3)",
            params![
                identity.version() as u8,
                identity.digest().as_slice(),
                "https://articles.example/different"
            ],
        )
        .unwrap();
    let operation = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Read(Some(10)),
    );
    assert_eq!(
        store.load(&scope(5), &article),
        Err(ReadingStoreError::IdentityMismatch)
    );
    assert_eq!(
        store.apply(&operation),
        Err(ReadingStoreError::IdentityMismatch)
    );
    assert_eq!(store.receipt(&operation), Ok(None));
    let count: i64 = fixture
        .query_row("SELECT count(*) FROM decisions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn inconsistent_receipts_and_orphaned_decisions_fail_closed() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("integrity");
    let first = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Read(Some(10)),
    );
    let second = command(
        2,
        scope(5),
        article.clone(),
        1,
        ReadingDecision::Saved(Some(20)),
    );
    store.apply(&first).unwrap();
    store.apply(&second).unwrap();

    // A separate fixture connection simulates an externally damaged database.
    let fixture = Connection::open(database(&directory)).unwrap();
    fixture.pragma_update(None, "foreign_keys", false).unwrap();
    fixture
        .execute("UPDATE decisions SET revision = 1", [])
        .unwrap();
    assert_eq!(store.receipt(&second), Err(ReadingStoreError::Database));
    assert_eq!(store.apply(&second), Err(ReadingStoreError::Database));

    fixture.execute("DELETE FROM articles", []).unwrap();
    assert_eq!(
        store.load(&scope(5), &article),
        Err(ReadingStoreError::Database)
    );
    assert_eq!(store.receipt(&first), Err(ReadingStoreError::Database));
    assert_eq!(store.apply(&first), Err(ReadingStoreError::Database));
}
