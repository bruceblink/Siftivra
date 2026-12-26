//! Transaction failure must not publish a partial snapshot.

use super::*;
use crate::ReadingScope;
use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};

fn memory_store() -> ReadingStore {
    let connection = Connection::open_in_memory().unwrap();
    connection
        .pragma_update(None, "foreign_keys", true)
        .unwrap();
    connection
        .execute_batch(crate::schema::ARTICLE_SCHEMA)
        .unwrap();
    connection
        .execute_batch(crate::schema::READING_SCHEMA)
        .unwrap();
    connection
        .pragma_update(None, "user_version", crate::schema::SCHEMA_VERSION)
        .unwrap();
    ReadingStore { connection }
}

#[test]
fn restore_rolls_back_all_commands_when_a_receipt_write_fails() {
    let mut store = memory_store();
    let scope = ReadingScope::new(
        "https://service.example",
        "node",
        "account",
        "profile",
        "ns",
    )
    .unwrap();
    let article = CanonicalArticleUrl::parse("https://articles.example/test").unwrap();
    let commands: Vec<_> = (0..2)
        .map(|revision| {
            ReadingCommand::new(
                Uuid::from_u128(revision as u128 + 1),
                scope.clone(),
                article.clone(),
                revision,
                ReadingDecision::Saved(Some(revision + 1)),
            )
            .unwrap()
        })
        .collect();
    let mut original = memory_store();
    for command in &commands {
        original.apply(command).unwrap();
    }
    let mut bytes = Vec::new();
    original.export_snapshot(&mut bytes).unwrap();
    let mut input = bytes.as_slice();
    let header = read_header(&mut input).unwrap();
    store
        .connection
        .execute_batch(
            "CREATE TRIGGER fail_second BEFORE INSERT ON receipts
         WHEN NEW.applied_revision=2 BEGIN SELECT RAISE(ABORT, 'test failure'); END;",
        )
        .unwrap();
    assert!(restore_stream(&mut store, &mut input, &header).is_err());
    assert_eq!(store.load(&scope, &article).unwrap(), Default::default());
    for command in &commands {
        assert_eq!(store.receipt(command), Ok(None));
    }
    store
        .connection
        .execute_batch("DROP TRIGGER fail_second;")
        .unwrap();
    let mut input = bytes.as_slice();
    let header = read_header(&mut input).unwrap();
    restore_stream(&mut store, &mut input, &header).unwrap();
    assert_eq!(store.load(&scope, &article).unwrap().revision, 2);
}

#[test]
fn streaming_snapshot_exceeds_the_old_memory_limit_without_losing_receipts() {
    let mut original = memory_store();
    let scope = ReadingScope::new(
        "https://service.example",
        "node",
        "account",
        "profile",
        "ns",
    )
    .unwrap();
    let article =
        CanonicalArticleUrl::parse(&format!("https://articles.example/{}", "x".repeat(3800)))
            .unwrap();
    let make = |revision| {
        ReadingCommand::new(
            Uuid::from_u128(revision as u128 + 1),
            scope.clone(),
            article.clone(),
            revision,
            ReadingDecision::Saved(Some(revision)),
        )
        .unwrap()
    };
    let tx = original.connection.transaction().unwrap();
    for revision in 0..4500 {
        assert!(matches!(
            apply_in_transaction(&tx, &make(revision)),
            Ok(ReadingOutcome::Committed(_))
        ));
    }
    tx.commit().unwrap();
    let mut bytes = Vec::new();
    original.export_snapshot(&mut bytes).unwrap();
    assert!(bytes.len() > 16 * 1024 * 1024);
    let mut restored = memory_store();
    let mut input = bytes.as_slice();
    let header = read_header(&mut input).unwrap();
    restore_stream(&mut restored, &mut input, &header).unwrap();
    assert_eq!(
        restored.load(&scope, &article),
        original.load(&scope, &article)
    );
    for revision in [0, 1, 4499] {
        assert_eq!(
            restored.receipt(&make(revision)),
            original.receipt(&make(revision))
        );
    }
    assert!(matches!(
        restored.apply(&make(0)),
        Ok(ReadingOutcome::Replayed(_))
    ));
}

#[test]
fn streaming_snapshot_preserves_more_than_one_hundred_thousand_receipts() {
    let mut original = memory_store();
    let scope = ReadingScope::new(
        "https://service.example",
        "node",
        "account",
        "profile",
        "ns",
    )
    .unwrap();
    let article = CanonicalArticleUrl::parse("https://articles.example/long-lived").unwrap();
    let make = |revision| {
        ReadingCommand::new(
            Uuid::from_u128(revision as u128 + 1),
            scope.clone(),
            article.clone(),
            revision,
            ReadingDecision::Read(Some(revision)),
        )
        .unwrap()
    };
    let tx = original.connection.transaction().unwrap();
    for revision in 0..100_001 {
        assert!(matches!(
            apply_in_transaction(&tx, &make(revision)),
            Ok(ReadingOutcome::Committed(_))
        ));
    }
    tx.commit().unwrap();
    let mut bytes = Vec::new();
    original.export_snapshot(&mut bytes).unwrap();
    let mut restored = memory_store();
    let mut input = bytes.as_slice();
    let header = read_header(&mut input).unwrap();
    restore_stream(&mut restored, &mut input, &header).unwrap();
    assert_eq!(restored.load(&scope, &article).unwrap().revision, 100_001);
    for revision in [0, 99_999, 100_000] {
        assert_eq!(
            restored.receipt(&make(revision)),
            original.receipt(&make(revision))
        );
    }
}
