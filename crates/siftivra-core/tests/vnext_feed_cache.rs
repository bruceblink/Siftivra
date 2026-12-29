//! Public Feed cache behavior across repeated source and time queries.

use siftivra_core::vnext::CanonicalArticleUrl;
use siftivra_core::vnext::feed::{
    ArticleObservation, FeedApplication, FeedApply, FeedFailure, FeedQuery, FeedScope,
    FeedViewStatus, RemoteIdKind,
};

fn query(node: &str, since_ms: u64) -> FeedQuery {
    FeedQuery {
        scope: FeedScope::new(node, "account", "profile").unwrap(),
        sources: ["source".to_owned()].into_iter().collect(),
        since_ms: Some(since_ms),
        limit: 10,
    }
}

fn article(name: &str) -> ArticleObservation {
    let url = format!("https://example.test/{name}");
    ArticleObservation {
        source_id: "source".into(),
        remote_id: name.into(),
        remote_id_kind: RemoteIdKind::Text,
        canonical_url: CanonicalArticleUrl::parse(&url).unwrap(),
        original_url: url,
        title: format!("Article {name}"),
        published_at_ms: Some(20_000),
        observed_at_ms: None,
    }
}

#[test]
fn revisiting_a_snapshot_protects_it_from_eviction_on_later_refresh() {
    let mut app = FeedApplication::default();
    for since in 1..=16 {
        let ticket = app.start(query("node-a", since)).unwrap();
        assert_eq!(
            app.apply(&ticket, Ok(vec![article(&since.to_string())])),
            FeedApply::Applied
        );
    }

    // Revisiting a cached query makes it recently viewed even if the refresh
    // is cancelled and no replacement snapshot is accepted.
    let revisit = app.start(query("node-a", 1)).unwrap();
    assert_eq!(app.articles()[0].observations[0].remote_id, "1");
    app.cancel();
    assert_eq!(app.apply(&revisit, Ok(vec![])), FeedApply::Rejected);

    let newest = app.start(query("node-a", 17)).unwrap();
    assert_eq!(
        app.apply(&newest, Ok(vec![article("17")])),
        FeedApply::Applied
    );

    let recent = app.start(query("node-a", 1)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: true },
        "the revisited snapshot should remain in the bounded cache"
    );
    assert_eq!(
        app.apply(&recent, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(app.articles()[0].observations[0].remote_id, "1");

    let oldest = app.start(query("node-a", 2)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: false },
        "the least recently viewed snapshot should be evicted"
    );
    app.cancel();
    assert_eq!(app.apply(&oldest, Ok(vec![])), FeedApply::Rejected);
}

#[test]
fn cached_empty_results_remain_distinct_from_other_scopes() {
    let mut app = FeedApplication::default();
    let empty = app.start(query("node-a", 1)).unwrap();
    assert_eq!(app.apply(&empty, Ok(vec![])), FeedApply::Applied);

    let other = app.start(query("node-b", 1)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: false }
    );
    assert_eq!(
        app.apply(&other, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );

    let retry = app.start(query("node-a", 1)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: true }
    );
    assert_eq!(
        app.apply(&retry, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(503),
            retained: true
        }
    );
    assert!(app.articles().is_empty());
}
