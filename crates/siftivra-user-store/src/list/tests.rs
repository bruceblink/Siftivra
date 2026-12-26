use std::sync::atomic::{AtomicU64, Ordering};

use siftivra_core::vnext::ReadingDecision;
use uuid::Uuid;

use super::*;
use crate::{READING_DB_FILE, ReadingCommand, ReadingOutcome};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Profile(std::path::PathBuf);

impl Profile {
    fn new() -> Self {
        loop {
            let path = std::env::temp_dir().join(format!(
                "siftivra-list-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match ReadingStore::create(&path) {
                Ok(store) => {
                    drop(store);
                    return Self(path);
                }
                Err(ReadingStoreError::AlreadyExists) => continue,
                Err(error) => panic!("create test profile: {error}"),
            }
        }
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scope(account: &str) -> ReadingScope {
    ReadingScope::new(
        "https://service.example",
        "node",
        account,
        "profile",
        "source",
    )
    .unwrap()
}

fn save(store: &mut ReadingStore, id: u128, account: &str, decision: ReadingDecision) {
    let article = CanonicalArticleUrl::parse(&format!("https://articles.example/{id}")).unwrap();
    let command =
        ReadingCommand::new(Uuid::from_u128(id), scope(account), article, 0, decision).unwrap();
    assert!(matches!(
        store.apply(&command),
        Ok(ReadingOutcome::Committed(_))
    ));
}

#[test]
fn pages_are_stable_and_bound_to_scope_and_kind() {
    let profile = Profile::new();
    let mut store = ReadingStore::open(&profile.0).unwrap();
    for id in 1..=4 {
        save(&mut store, id, "a", ReadingDecision::Saved(Some(10)));
    }
    save(&mut store, 5, "a", ReadingDecision::Hidden(Some(20)));
    save(&mut store, 6, "b", ReadingDecision::Saved(Some(30)));
    let first = store
        .list(&scope("a"), ReadingListKind::Saved, None, 2)
        .unwrap();
    assert_eq!(first.entries.len(), 2);
    let cursor = first.next.unwrap();
    assert_eq!(
        store.list(&scope("b"), ReadingListKind::Saved, Some(&cursor), 2),
        Err(ReadingStoreError::InvalidCommand)
    );
    assert_eq!(
        store.list(&scope("a"), ReadingListKind::Hidden, Some(&cursor), 2),
        Err(ReadingStoreError::InvalidCommand)
    );
    let second = store
        .list(&scope("a"), ReadingListKind::Saved, Some(&cursor), 2)
        .unwrap();
    assert_eq!(second.entries.len(), 2);
    assert!(second.next.is_none());
    for entry in &first.entries {
        assert!(
            !second
                .entries
                .iter()
                .any(|other| other.article == entry.article)
        );
    }
    let hidden = store
        .list(&scope("a"), ReadingListKind::Hidden, None, 1)
        .unwrap();
    assert_eq!(hidden.entries.len(), 1);
    assert_eq!(hidden.entries[0].state.decisions.hidden_at_ms, Some(20));
    assert!(hidden.next.is_none());
    assert_eq!(
        store.list(&scope("a"), ReadingListKind::Saved, None, 0),
        Err(ReadingStoreError::InvalidCommand)
    );
    assert_eq!(
        store.list(
            &scope("a"),
            ReadingListKind::Saved,
            None,
            MAX_READING_LIST_PAGE + 1
        ),
        Err(ReadingStoreError::InvalidCommand)
    );
}

#[test]
fn damaged_url_fails_the_page_without_advancing() {
    let profile = Profile::new();
    let mut store = ReadingStore::open(&profile.0).unwrap();
    save(&mut store, 1, "a", ReadingDecision::Saved(Some(10)));
    let fixture = rusqlite::Connection::open(profile.0.join(READING_DB_FILE)).unwrap();
    fixture
        .execute(
            "UPDATE articles SET canonical_url='https://articles.example/other'",
            [],
        )
        .unwrap();
    assert_eq!(
        store.list(&scope("a"), ReadingListKind::Saved, None, 1),
        Err(ReadingStoreError::IdentityMismatch)
    );
    fixture
        .execute("UPDATE articles SET canonical_url='invalid URL'", [])
        .unwrap();
    assert_eq!(
        store.list(&scope("a"), ReadingListKind::Saved, None, 1),
        Err(ReadingStoreError::Database)
    );
}

#[test]
fn version_one_lists_existing_urls_without_upgrading() {
    let profile = Profile::new();
    {
        let store = ReadingStore::open(&profile.0).unwrap();
        store
            .connection
            .execute_batch("DROP TABLE receipts; DROP TABLE decisions;")
            .unwrap();
        store
            .connection
            .execute_batch(&crate::schema::READING_SCHEMA.replace("3316", "3092"))
            .unwrap();
        store
            .connection
            .pragma_update(None, "user_version", 1)
            .unwrap();
    }
    let mut store = ReadingStore::open(&profile.0).unwrap();
    save(&mut store, 1, "a", ReadingDecision::Saved(Some(10)));
    drop(store);
    let store = ReadingStore::open(&profile.0).unwrap();
    let page = store
        .list(&scope("a"), ReadingListKind::Saved, None, 10)
        .unwrap();
    assert_eq!(
        page.entries[0].article.as_str(),
        "https://articles.example/1"
    );
    assert_eq!(page.entries[0].state.decisions.saved_at_ms, Some(10));
    let version: i32 = store
        .connection
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .unwrap();
    assert_eq!(version, 1);
}

#[test]
fn later_list_remains_independent_across_reopen_and_page_boundaries() {
    let profile = Profile::new();
    let mut store = ReadingStore::open(&profile.0).unwrap();
    save(&mut store, 1, "a", ReadingDecision::Later(Some(10)));
    save(&mut store, 2, "a", ReadingDecision::Later(Some(20)));
    save(&mut store, 3, "a", ReadingDecision::Later(Some(10)));
    save(&mut store, 4, "a", ReadingDecision::Saved(Some(30)));
    save(&mut store, 5, "a", ReadingDecision::Hidden(Some(40)));
    save(&mut store, 6, "b", ReadingDecision::Later(Some(50)));
    let article = CanonicalArticleUrl::parse("https://articles.example/1").unwrap();
    let saved = ReadingCommand::new(
        Uuid::from_u128(7),
        scope("a"),
        article.clone(),
        1,
        ReadingDecision::Saved(Some(60)),
    )
    .unwrap();
    store.apply(&saved).unwrap();
    drop(store);

    let mut store = ReadingStore::open(&profile.0).unwrap();
    let first = store
        .list(&scope("a"), ReadingListKind::Later, None, 1)
        .unwrap();
    assert_eq!(first.entries.len(), 1);
    assert_eq!(
        first.entries[0].article.as_str(),
        "https://articles.example/2"
    );
    let cursor = first.next.unwrap();
    for (account, kind) in [
        ("b", ReadingListKind::Later),
        ("a", ReadingListKind::Saved),
        ("a", ReadingListKind::Hidden),
    ] {
        assert_eq!(
            store.list(&scope(account), kind, Some(&cursor), 2),
            Err(ReadingStoreError::InvalidCommand)
        );
    }
    let second = store
        .list(&scope("a"), ReadingListKind::Later, Some(&cursor), 2)
        .unwrap();
    assert!(second.next.is_none());
    assert_eq!(second.entries.len(), 2);
    assert_ne!(second.entries[0].article, second.entries[1].article);
    assert!(
        second
            .entries
            .iter()
            .all(|entry| entry.state.decisions.later_at_ms == Some(10))
    );
    let unset = ReadingCommand::new(
        Uuid::from_u128(8),
        scope("a"),
        article.clone(),
        2,
        ReadingDecision::Later(None),
    )
    .unwrap();
    store.apply(&unset).unwrap();
    let later = store
        .list(&scope("a"), ReadingListKind::Later, None, 10)
        .unwrap();
    assert_eq!(later.entries.len(), 2);
    assert!(later.entries.iter().all(|entry| entry.article != article));
    let saved = store
        .list(&scope("a"), ReadingListKind::Saved, None, 10)
        .unwrap();
    assert_eq!(saved.entries.len(), 2);
    assert_eq!(saved.entries[0].article, article);
    assert_eq!(saved.entries[0].state.decisions.saved_at_ms, Some(60));
    assert_eq!(saved.entries[0].state.decisions.later_at_ms, None);
}
