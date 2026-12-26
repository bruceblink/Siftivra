use super::*;
use crate::vnext::CanonicalArticleUrl;
use crate::vnext::feed::{ArticleObservation, FeedApply, FeedQuery};

fn query(namespace: &str, source: &str, since_ms: Option<u64>) -> FeedQuery {
    FeedQuery {
        namespace: namespace.into(),
        sources: [source.to_owned()].into_iter().collect(),
        since_ms,
        limit: 10,
    }
}

fn article(source: &str, name: &str, time: u64) -> ArticleObservation {
    let url = format!("https://example.test/{name}");
    ArticleObservation {
        source_id: source.into(),
        remote_id: name.into(),
        canonical_url: CanonicalArticleUrl::parse(&url).unwrap(),
        original_url: url,
        title: format!("Article {name}"),
        published_at_ms: Some(time),
    }
}

#[test]
fn status_distinguishes_empty_retained_failure_and_new_scope() {
    let mut app = FeedApplication::default();
    assert_eq!(app.view("").status(), FeedViewStatus::Idle);
    let first = app.start(query("node-a", "a", None)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: false }
    );
    assert_eq!(app.apply(&first, Ok(vec![])), FeedApply::Applied);
    assert_eq!(app.view("").status(), FeedViewStatus::Ready { empty: true });
    let retry = app.start(query("node-a", "a", None)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: true }
    );
    app.apply(&retry, Err(FeedFailure::Http(503).into()));
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(503),
            retained: true
        }
    );
    let cancelled = app.start(query("node-a", "a", None)).unwrap();
    app.cancel();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Http(503),
            retained: true
        }
    );
    assert_eq!(app.apply(&cancelled, Ok(vec![])), FeedApply::Rejected);
    let changed = app.start(query("node-a", "b", Some(1000))).unwrap();
    assert_eq!(app.apply(&retry, Ok(vec![])), FeedApply::Rejected);
    app.apply(&changed, Err(FeedFailure::Partial.into()));
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Failed {
            failure: FeedFailure::Partial,
            retained: false
        }
    );
    assert_eq!(app.view("").articles().count(), 0);
    app.start(query("node-b", "a", None)).unwrap();
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: false }
    );
}

#[test]
fn search_selection_and_anchor_follow_visible_observations() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node-a", "a", None)).unwrap();
    let rows = vec![
        article("a", "first", 30),
        article("a", "second", 20),
        article("a", "third", 10),
    ];
    app.apply(&ticket, Ok(rows));
    let second = app.articles()[1].identity;
    assert!(app.select_visible("SECOND", second));
    assert!(!app.select_visible("third", second));
    assert!(app.view("third").selected().is_none());
    assert_eq!(app.view("  SeCoNd ").selected().unwrap().identity, second);
    let anchor = FeedAnchor {
        article: second,
        offset_px: 17,
    };
    assert_eq!(
        app.view("second").anchor(anchor),
        Some(VisibleAnchor {
            row: 0,
            offset_px: 17
        })
    );
    assert_eq!(
        app.view("third").anchor(anchor),
        Some(VisibleAnchor {
            row: 0,
            offset_px: 0
        })
    );
    assert_eq!(app.view("missing").anchor(anchor), None);
    assert_eq!(app.view("missing").articles().count(), 0);
    assert_eq!(
        app.view("missing").status(),
        FeedViewStatus::Ready { empty: false }
    );
    assert_eq!(app.view("A").articles().count(), 3);
}

#[test]
fn refresh_restores_nearest_surviving_anchor_and_node_change_clears_it() {
    let mut app = FeedApplication::default();
    let q = query("node-a", "a", None);
    let ticket = app.start(q.clone()).unwrap();
    app.apply(
        &ticket,
        Ok(vec![
            article("a", "first", 30),
            article("a", "second", 20),
            article("a", "third", 10),
        ]),
    );
    let first = app.articles()[0].identity;
    let second = app.articles()[1].identity;
    app.selection = Some(second);
    app.anchor = Some(FeedAnchor {
        article: second,
        offset_px: 17,
    });
    let refresh = app.start(q).unwrap();
    app.apply(
        &refresh,
        Ok(vec![article("a", "first", 30), article("a", "third", 10)]),
    );
    assert_eq!(app.selection, None);
    assert_eq!(
        app.anchor,
        Some(FeedAnchor {
            article: first,
            offset_px: 0
        })
    );
    app.start(query("node-b", "a", None)).unwrap();
    assert_eq!(app.anchor, None);
    assert!(app.view("").selected().is_none());
}
