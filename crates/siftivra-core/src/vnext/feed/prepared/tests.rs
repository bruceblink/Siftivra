use std::collections::BTreeMap;
use std::sync::Arc;

use super::*;
use crate::vnext::CanonicalArticleUrl;
use crate::vnext::feed::{
    ArticleObservation, FeedApplication, FeedApply, FeedRead, FeedScope, FeedSourceStatus,
    FeedSourceUpdate, RemoteIdKind,
};

fn query() -> FeedQuery {
    FeedQuery {
        scope: FeedScope::new("node", "account", "profile").unwrap(),
        sources: ["a".to_owned(), "b".to_owned()].into_iter().collect(),
        since_ms: None,
        limit: 30,
    }
}

fn row(source: &str, url: &str, time: u64) -> ArticleObservation {
    ArticleObservation {
        source_id: source.into(),
        remote_id: source.into(),
        remote_id_kind: RemoteIdKind::Text,
        original_url: url.into(),
        canonical_url: CanonicalArticleUrl::parse(url).unwrap(),
        title: source.into(),
        published_at_ms: Some(time),
        observed_at_ms: None,
    }
}

fn read() -> FeedRead {
    FeedRead {
        observations: vec![
            row("a", "https://example.test/shared", 2),
            row("b", "https://EXAMPLE.test:443/shared", 3),
            row("a", "https://example.test/other", 3),
        ],
        source_updates: BTreeMap::from([(
            "a".into(),
            FeedSourceUpdate {
                status: FeedSourceStatus::Fetched,
                updated_at_ms: Some(42),
            },
        )]),
    }
}

#[test]
fn preparation_can_cancel_before_and_during_work() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query()).unwrap();
    assert!(PreparedFeedRead::prepare(&ticket, read(), || false).is_none());
    let mut checks = 0;
    let result = PreparedFeedRead::prepare(&ticket, read(), || {
        checks += 1;
        checks < 3
    });
    assert!(result.is_none());
    assert!(checks >= 3);
    assert!(app.articles().is_empty());
    assert!(PreparedFeedRead::prepare(&ticket, read(), || true).is_some());

    // No update entries: checks occur at entry and at rows 0, 64 and 128.
    let many = FeedRead {
        observations: (0..192)
            .map(|_| row("a", "https://example.test/shared", 1))
            .collect(),
        ..FeedRead::default()
    };
    let mut checks = 0;
    let result = PreparedFeedRead::prepare(&ticket, many, || {
        checks += 1;
        checks < 4
    });
    assert!(result.is_none());
    assert_eq!(checks, 4);
}

#[test]
fn prepared_results_are_bound_to_the_ticket_and_preserve_the_pending_request() {
    let mut app = FeedApplication::default();
    let mut other = FeedApplication::default();
    let ticket = app.start(query()).unwrap();
    let foreign = other.start(query()).unwrap();
    let prepared = PreparedFeedRead::prepare(&foreign, read(), || true)
        .unwrap()
        .unwrap();
    assert_eq!(
        app.apply_prepared_read(&ticket, Ok(prepared), Arc::default()),
        FeedApply::Rejected
    );
    let prepared = PreparedFeedRead::prepare(&ticket, read(), || true)
        .unwrap()
        .unwrap();
    assert_eq!(
        app.apply_prepared_read(&ticket, Ok(prepared), Arc::default()),
        FeedApply::Applied
    );
    assert_eq!(app.articles().len(), 2);
    assert_eq!(
        app.articles()[0].canonical_url.as_str(),
        "https://example.test/other"
    );
    assert_eq!(app.articles()[1].observations.len(), 2);
    assert_eq!(app.articles()[1].observations[0].source_id, "b");
    assert_eq!(
        app.view("").source_updates().unwrap()["a"].updated_at_ms,
        Some(42)
    );
}

#[test]
fn preparation_rejects_sources_outside_the_ticket() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query()).unwrap();
    let mut invalid = read();
    invalid.observations[0].source_id = "other".into();
    let result = PreparedFeedRead::prepare(&ticket, invalid, || true).unwrap();
    assert!(matches!(result, Err(problem) if problem.failure == FeedFailure::InvalidResponse));
    let mut invalid = read();
    invalid
        .source_updates
        .insert("other".into(), invalid.source_updates["a"]);
    let result = PreparedFeedRead::prepare(&ticket, invalid, || true).unwrap();
    assert!(matches!(result, Err(problem) if problem.failure == FeedFailure::InvalidResponse));
}
