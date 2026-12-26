//! Public API tests for the isolated reading database.

mod support;

use siftivra_core::vnext::{CanonicalArticleUrl, ReaderDecisions, ReadingDecision};
use siftivra_user_store::{
    ReadingCommand, ReadingOutcome, ReadingReceipt, ReadingScope, ReadingState, ReadingStore,
    ReadingStoreError,
};
use uuid::Uuid;

use support::*;

#[path = "reading_store/clock_cache.rs"]
mod clock_cache;
#[path = "reading_store/failures.rs"]
mod failures;
#[path = "reading_store/process.rs"]
mod process;
#[path = "reading_store/profile.rs"]
mod profile;
#[path = "reading_store/snapshot.rs"]
mod snapshot;

fn receipt(id: u128, revision: u64) -> ReadingReceipt {
    ReadingReceipt {
        operation_id: Uuid::from_u128(id),
        revision,
    }
}

#[test]
fn url_identity_and_independent_decisions_survive_reopen() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let original = article("release");
    // Different source IDs can report the same canonical URL. Only the URL
    // enters the reading command, so the remote IDs do not influence identity.
    let observations = [
        ("source-a-id", "https://ARTICLES.example:443/release"),
        ("source-b-id", "https://articles.example/release"),
    ];
    let alternate = CanonicalArticleUrl::parse(observations[0].1).unwrap();
    assert_ne!(observations[0].0, observations[1].0);
    assert_eq!(alternate.identity(), original.identity());
    let decisions = [
        ReadingDecision::Read(Some(10)),
        ReadingDecision::Saved(Some(20)),
        ReadingDecision::Later(Some(30)),
        ReadingDecision::Hidden(Some(40)),
        ReadingDecision::Saved(None),
    ];
    for (index, decision) in decisions.into_iter().enumerate() {
        let revision = index as u64;
        let operation = command(
            revision as u128 + 1,
            scope(5),
            alternate.clone(),
            revision,
            decision,
        );
        assert_eq!(
            store.apply(&operation),
            Ok(ReadingOutcome::Committed(receipt(
                revision as u128 + 1,
                revision + 1
            )))
        );
    }
    let expected = ReadingState {
        revision: 5,
        decisions: ReaderDecisions {
            read_at_ms: Some(10),
            saved_at_ms: None,
            later_at_ms: Some(30),
            hidden_at_ms: Some(40),
        },
    };
    assert_eq!(store.load(&scope(5), &original), Ok(expected));
    assert_eq!(
        store.load(&scope(5), &article("release?edition=2")),
        Ok(ReadingState::default())
    );
    drop(store);
    let reopened = ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(reopened.load(&scope(5), &original), Ok(expected));
    assert_eq!(reopened.load(&scope(5), &alternate), Ok(expected));
}

#[test]
fn five_scope_components_do_not_share_reading_state_or_receipts() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("scope");
    let original = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(7)),
    );
    store.apply(&original).unwrap();
    for field in 0..5 {
        let other_scope = scope(field);
        assert_eq!(
            store.load(&other_scope, &article),
            Ok(ReadingState::default())
        );
        let other = command(
            10 + field as u128,
            scope(field),
            article.clone(),
            0,
            ReadingDecision::Hidden(Some(8)),
        );
        assert_eq!(store.receipt(&other), Ok(None));
        store.apply(&other).unwrap();
        assert_eq!(
            store
                .load(&scope(field), &article)
                .unwrap()
                .decisions
                .saved_at_ms,
            None
        );
    }
    assert_eq!(
        store
            .load(&scope(5), &article)
            .unwrap()
            .decisions
            .saved_at_ms,
        Some(7)
    );
    assert_eq!(
        store
            .load(&scope(5), &article)
            .unwrap()
            .decisions
            .hidden_at_ms,
        None
    );
    let other_scope_same_id = command(1, scope(0), article, 0, ReadingDecision::Saved(Some(7)));
    assert_eq!(store.receipt(&other_scope_same_id), Ok(None));
    assert_eq!(
        store.apply(&other_scope_same_id),
        Err(ReadingStoreError::OperationConflict)
    );
}

#[test]
fn scope_endpoint_normalization_does_not_merge_distinct_components() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("scope-encoding");
    let equivalent = ReadingScope::new(
        "HTTPS://SERVICE.EXAMPLE:443/api/",
        "node-a",
        "account-a",
        "profile-a",
        "namespace-a",
    )
    .unwrap();
    let operation = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(5)),
    );
    store.apply(&operation).unwrap();
    assert_eq!(
        store
            .load(&equivalent, &article)
            .unwrap()
            .decisions
            .saved_at_ms,
        Some(5)
    );

    let first = ReadingScope::new("https://service.example/api", "a|b", "c", "p", "n").unwrap();
    let second = ReadingScope::new("https://service.example/api", "a", "b|c", "p", "n").unwrap();
    let operation = command(2, first, article.clone(), 0, ReadingDecision::Read(Some(6)));
    store.apply(&operation).unwrap();
    assert_eq!(store.load(&second, &article), Ok(ReadingState::default()));
}

#[test]
fn replay_returns_original_receipt_after_newer_operations_and_reopen() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let article = article("replay");
    let first = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Read(Some(10)),
    );
    let second = command(2, scope(5), article.clone(), 1, ReadingDecision::Read(None));
    assert_eq!(
        store.apply(&first),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );
    assert_eq!(
        store.apply(&second),
        Ok(ReadingOutcome::Committed(receipt(2, 2)))
    );
    drop(store);
    let mut store = ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(store.receipt(&first), Ok(Some(receipt(1, 1))));
    assert_eq!(
        store.apply(&first),
        Ok(ReadingOutcome::Replayed(receipt(1, 1)))
    );
    assert_eq!(
        store.load(&scope(5), &article),
        Ok(ReadingState {
            revision: 2,
            decisions: ReaderDecisions::default()
        })
    );
    for altered in [
        command(
            1,
            scope(5),
            article.clone(),
            0,
            ReadingDecision::Read(Some(11)),
        ),
        command(
            1,
            scope(5),
            article.clone(),
            1,
            ReadingDecision::Read(Some(10)),
        ),
        command(
            1,
            scope(5),
            article.clone(),
            0,
            ReadingDecision::Saved(Some(10)),
        ),
        command(
            1,
            scope(5),
            support::article("different"),
            0,
            ReadingDecision::Read(Some(10)),
        ),
    ] {
        assert_eq!(
            store.apply(&altered),
            Err(ReadingStoreError::OperationConflict)
        );
    }
    let stale = command(
        3,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(12)),
    );
    assert_eq!(
        store.apply(&stale),
        Err(ReadingStoreError::RevisionConflict)
    );
    assert_eq!(store.receipt(&stale), Ok(None));
    assert_eq!(store.load(&scope(5), &article).unwrap().revision, 2);
}

#[test]
fn invalid_scope_and_command_inputs_are_rejected_before_storage() {
    for endpoint in [
        "",
        "file:///tmp/data",
        "https://user:pass@service.example",
        "https://service.example/?secret=x",
        "https://service.example/#fragment",
        "https://service.example/ bad",
    ] {
        assert_eq!(
            ReadingScope::new(endpoint, "node", "account", "profile", "namespace").err(),
            Some(ReadingStoreError::InvalidScope)
        );
    }
    for field in ["", " node", "node\n", &"x".repeat(257)] {
        assert_eq!(
            ReadingScope::new(
                "https://service.example",
                field,
                "account",
                "profile",
                "namespace"
            )
            .err(),
            Some(ReadingStoreError::InvalidScope)
        );
    }
    let article = article("invalid");
    assert_eq!(
        ReadingCommand::new(
            Uuid::nil(),
            scope(5),
            article.clone(),
            0,
            ReadingDecision::Read(None)
        )
        .err(),
        Some(ReadingStoreError::InvalidCommand)
    );
    assert_eq!(
        ReadingCommand::new(
            Uuid::from_u128(1),
            scope(5),
            article.clone(),
            u64::MAX,
            ReadingDecision::Read(None)
        )
        .err(),
        Some(ReadingStoreError::InvalidCommand)
    );
    assert_eq!(
        ReadingCommand::new(
            Uuid::from_u128(1),
            scope(5),
            article,
            0,
            ReadingDecision::Read(Some(u64::MAX))
        )
        .err(),
        Some(ReadingStoreError::InvalidCommand)
    );
}
