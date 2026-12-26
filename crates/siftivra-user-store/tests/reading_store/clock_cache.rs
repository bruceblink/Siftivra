//! Regression tests across clock changes and independent cache lifecycles.

use super::*;
use siftivra_storage::{CacheWriteOutcome, Storage, StorageScope};
use siftivra_user_store::ReadingListKind;

#[test]
fn later_revision_wins_after_clock_moves_back_but_list_uses_timestamps() {
    let directory = TestDirectory::new();
    let mut store = store(&directory);
    let first_article = article("clock-first");
    let second_article = article("clock-second");
    let first = command(
        1,
        scope(5),
        first_article.clone(),
        0,
        ReadingDecision::Saved(Some(300)),
    );
    let second = command(
        2,
        scope(5),
        second_article.clone(),
        0,
        ReadingDecision::Saved(Some(200)),
    );
    let later = command(
        3,
        scope(5),
        first_article.clone(),
        1,
        ReadingDecision::Saved(Some(100)),
    );
    assert_eq!(
        store.apply(&first),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );
    assert_eq!(
        store.apply(&second),
        Ok(ReadingOutcome::Committed(receipt(2, 1)))
    );
    assert_eq!(
        store.apply(&later),
        Ok(ReadingOutcome::Committed(receipt(3, 2)))
    );
    drop(store);

    let mut reopened = ReadingStore::open(directory.profile()).unwrap();
    let state = reopened.load(&scope(5), &first_article).unwrap();
    assert_eq!(state.revision, 2);
    assert_eq!(state.decisions.saved_at_ms, Some(100));
    assert_eq!(reopened.receipt(&first), Ok(Some(receipt(1, 1))));
    assert_eq!(reopened.receipt(&later), Ok(Some(receipt(3, 2))));
    assert_eq!(
        reopened.apply(&first),
        Ok(ReadingOutcome::Replayed(receipt(1, 1)))
    );
    assert_eq!(reopened.load(&scope(5), &first_article), Ok(state));

    // The list displays decision times, so the other article now appears first.
    let page = reopened
        .list(&scope(5), ReadingListKind::Saved, None, 10)
        .unwrap();
    assert_eq!(page.entries.len(), 2);
    assert_eq!(page.entries[0].article, second_article);
    assert_eq!(page.entries[1].article, first_article);
    assert_eq!(page.entries[1].state, state);
    assert!(page.next.is_none());
}

#[test]
fn clearing_legacy_cache_does_not_remove_url_decisions_or_receipts() {
    let directory = TestDirectory::new();
    let cache_path = directory.path().join("legacy-cache.sqlite3");
    let cache_scope =
        StorageScope::new("node-a", "api-a", "account-a", "profile-a", "query-a").unwrap();
    let article = article("cache-isolation");
    let operation = command(
        1,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(42)),
    );
    let mut reader = store(&directory);
    let mut cache = Storage::open(&cache_path).unwrap();
    assert!(matches!(
        cache.put_cache_snapshot(&cache_scope, 10, b"synthetic cache", true),
        Ok(CacheWriteOutcome::Replaced)
    ));
    assert!(cache.get_cache_snapshot(&cache_scope).unwrap().is_some());
    assert_eq!(
        reader.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt(1, 1)))
    );
    assert!(cache.remove_cache_snapshot(&cache_scope).unwrap());
    assert!(cache.get_cache_snapshot(&cache_scope).unwrap().is_none());
    drop(cache);
    drop(reader);

    let cache = Storage::open_existing(&cache_path).unwrap();
    let mut reader = ReadingStore::open(directory.profile()).unwrap();
    assert!(cache.get_cache_snapshot(&cache_scope).unwrap().is_none());
    let state = reader.load(&scope(5), &article).unwrap();
    assert_eq!(state.revision, 1);
    assert_eq!(state.decisions.saved_at_ms, Some(42));
    assert_eq!(reader.receipt(&operation), Ok(Some(receipt(1, 1))));
    assert_eq!(
        reader.apply(&operation),
        Ok(ReadingOutcome::Replayed(receipt(1, 1)))
    );
    assert_eq!(reader.load(&scope(5), &article), Ok(state));
}
