use std::collections::BTreeMap;
use std::sync::Arc;

use super::{article, query};
use crate::vnext::feed::{
    FeedApplication, FeedApply, FeedCatalog, FeedFailure, FeedRead, FeedSourceStatus,
    FeedSourceUpdate,
};

fn update(status: FeedSourceStatus, updated_at_ms: Option<u64>) -> FeedSourceUpdate {
    FeedSourceUpdate {
        status,
        updated_at_ms,
    }
}

#[test]
fn source_updates_follow_the_exact_snapshot_through_failure_and_scope_change() {
    let mut app = FeedApplication::default();
    let first_query = query("node-a", "a", None);
    assert!(app.view("").source_updates().is_none());
    let ticket = app.start(first_query.clone()).unwrap();
    let updates = BTreeMap::from([("a".into(), update(FeedSourceStatus::Cached, Some(100)))]);
    let read = FeedRead {
        observations: vec![article("a", "first", 10)],
        source_updates: updates.clone(),
    };
    assert_eq!(
        app.apply_read(&ticket, Ok(read), Arc::default()),
        FeedApply::Applied
    );
    let retry = app.start(first_query.clone()).unwrap();
    assert_eq!(app.view("").source_updates(), Some(&updates));
    assert_eq!(
        app.apply_read(&retry, Err(FeedFailure::Http(503).into()), Arc::default()),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(app.view("").source_updates(), Some(&updates));

    let other = app.start(query("node-b", "a", None)).unwrap();
    assert!(app.view("").source_updates().is_none());
    assert_eq!(
        app.apply_read(&retry, Ok(FeedRead::default()), Arc::default()),
        FeedApply::Rejected
    );
    assert_eq!(
        app.apply_read(&other, Err(FeedFailure::Transport.into()), Arc::default()),
        FeedApply::Retained(FeedFailure::Transport)
    );
    let _back = app.start(first_query).unwrap();
    assert_eq!(app.view("").source_updates(), Some(&updates));
    assert_eq!(app.view("no match").source_updates(), Some(&updates));
}

#[test]
fn empty_success_replaces_articles_and_source_updates() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    let first = app.start(query.clone()).unwrap();
    let read = FeedRead {
        observations: vec![article("a", "first", 10)],
        source_updates: BTreeMap::from([(
            "a".into(),
            update(FeedSourceStatus::Fetched, Some(100)),
        )]),
    };
    assert_eq!(
        app.apply_read(&first, Ok(read), Arc::default()),
        FeedApply::Applied
    );
    let retry = app.start(query).unwrap();
    let empty = BTreeMap::from([("a".into(), update(FeedSourceStatus::Empty, None))]);
    assert_eq!(
        app.apply_read(
            &retry,
            Ok(FeedRead {
                observations: vec![],
                source_updates: empty.clone()
            }),
            Arc::default()
        ),
        FeedApply::Applied
    );
    assert!(app.articles().is_empty());
    assert_eq!(app.view("").source_updates(), Some(&empty));
}

#[test]
fn invalid_source_updates_do_not_replace_a_snapshot_and_legacy_apply_has_no_metadata() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    let first = app.start(query.clone()).unwrap();
    assert_eq!(
        app.apply_with_catalog(&first, Ok(vec![article("a", "first", 10)]), Arc::default()),
        FeedApply::Applied
    );
    assert_eq!(app.view("").source_updates().unwrap().len(), 0);
    let retry = app.start(query).unwrap();
    let invalid = FeedRead {
        observations: vec![],
        source_updates: BTreeMap::from([("other".into(), update(FeedSourceStatus::Empty, None))]),
    };
    assert_eq!(
        app.apply_read(&retry, Ok(invalid), Arc::new(FeedCatalog::default())),
        FeedApply::Retained(FeedFailure::InvalidResponse)
    );
    assert_eq!(app.articles().len(), 1);
    assert!(app.view("").source_updates().unwrap().is_empty());
}
