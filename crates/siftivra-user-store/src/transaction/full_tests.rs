//! Exercise SQLite's real pager limit without filling a device.

use std::path::PathBuf;

use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use uuid::Uuid;

use crate::{
    ReadingCommand, ReadingOutcome, ReadingReceipt, ReadingScope, ReadingState, ReadingStore,
    ReadingStoreError,
};

struct TestProfile(PathBuf);

impl TestProfile {
    fn create() -> (Self, ReadingStore) {
        for suffix in 0.. {
            let path = std::env::temp_dir().join(format!(
                "siftivra-full-test-{}-{suffix}",
                std::process::id()
            ));
            match ReadingStore::create(&path) {
                Ok(store) => return (Self(path), store),
                Err(ReadingStoreError::AlreadyExists) => continue,
                Err(error) => panic!("cannot create isolated test profile: {error}"),
            }
        }
        unreachable!()
    }
}

impl Drop for TestProfile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn counts(store: &ReadingStore) -> (i64, i64, i64) {
    let count = |table: &str| {
        store
            .connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap()
    };
    (count("articles"), count("decisions"), count("receipts"))
}

#[test]
fn sqlite_full_rolls_back_and_same_operation_recovers_after_reopen() {
    let (profile, mut store) = TestProfile::create();
    let scope = ReadingScope::new(
        "https://service.example/api",
        "node",
        "account",
        "profile",
        "source",
    )
    .unwrap();
    let prior_article = CanonicalArticleUrl::parse("https://articles.example/prior").unwrap();
    let prior = ReadingCommand::new(
        Uuid::from_u128(1),
        scope.clone(),
        prior_article.clone(),
        0,
        ReadingDecision::Saved(Some(10)),
    )
    .unwrap();
    let prior_receipt = ReadingReceipt {
        operation_id: Uuid::from_u128(1),
        revision: 1,
    };
    assert_eq!(
        store.apply(&prior),
        Ok(ReadingOutcome::Committed(prior_receipt))
    );

    // A valid, large URL requires another SQLite page in this small database.
    let article =
        CanonicalArticleUrl::parse(&format!("https://articles.example/{}", "x".repeat(4000)))
            .unwrap();
    let operation = ReadingCommand::new(
        Uuid::from_u128(2),
        scope.clone(),
        article.clone(),
        0,
        ReadingDecision::Read(Some(20)),
    )
    .unwrap();
    let pragma = |store: &ReadingStore, name: &str| -> i64 {
        store
            .connection
            .query_row(&format!("PRAGMA {name}"), [], |row| row.get(0))
            .unwrap()
    };
    let original_limit = pragma(&store, "max_page_count");
    let pages = pragma(&store, "page_count");
    store
        .connection
        .pragma_update(None, "max_page_count", pages)
        .unwrap();
    assert_eq!(pragma(&store, "max_page_count"), pages);
    assert_eq!(store.apply(&operation), Err(ReadingStoreError::Full));
    assert_eq!(counts(&store), (1, 1, 1));
    assert_eq!(store.receipt(&prior), Ok(Some(prior_receipt)));
    assert_eq!(store.load(&scope, &article), Ok(ReadingState::default()));
    assert_eq!(store.receipt(&operation), Ok(None));

    store
        .connection
        .pragma_update(None, "max_page_count", original_limit)
        .unwrap();
    drop(store);
    let mut reopened = ReadingStore::open(&profile.0).unwrap();
    assert_eq!(reopened.receipt(&prior), Ok(Some(prior_receipt)));
    assert_eq!(
        reopened
            .load(&scope, &prior_article)
            .unwrap()
            .decisions
            .saved_at_ms,
        Some(10)
    );
    assert_eq!(reopened.receipt(&operation), Ok(None));
    let receipt = ReadingReceipt {
        operation_id: Uuid::from_u128(2),
        revision: 1,
    };
    assert_eq!(
        reopened.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt))
    );
    assert_eq!(
        reopened.apply(&operation),
        Ok(ReadingOutcome::Replayed(receipt))
    );
    assert_eq!(reopened.receipt(&operation), Ok(Some(receipt)));
    assert_eq!(
        reopened
            .load(&scope, &article)
            .unwrap()
            .decisions
            .read_at_ms,
        Some(20)
    );
    assert_eq!(counts(&reopened), (2, 2, 2));
}
