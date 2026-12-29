use super::*;
use crate::vnext::CanonicalArticleUrl;
use crate::vnext::feed::{ArticleObservation, FeedApply, FeedQuery, FeedScope, RemoteIdKind};

mod filters;
mod new_items;
mod source_updates;

fn query(namespace: &str, source: &str, since_ms: Option<u64>) -> FeedQuery {
    FeedQuery {
        scope: FeedScope::new(namespace, "account", "profile").unwrap(),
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
        remote_id_kind: RemoteIdKind::Text,
        canonical_url: CanonicalArticleUrl::parse(&url).unwrap(),
        original_url: url,
        title: format!("Article {name}"),
        published_at_ms: Some(time),
        observed_at_ms: None,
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
fn rejected_admission_keeps_the_current_view_and_pending_ticket() {
    let mut app = FeedApplication::default();
    let current = query("node-a", "a", None);
    let first = app.start(current.clone()).unwrap();
    app.apply(
        &first,
        Ok(vec![article("a", "first", 30), article("a", "second", 20)]),
    );
    let selected = app.articles()[1].identity;
    app.selection = Some(selected);
    let anchor = Some(FeedAnchor {
        article: selected,
        offset_px: 13,
    });
    app.anchor = anchor;
    let pending = app.start(current).unwrap();

    let rejected = app.start_with_admission(query("node-b", "b", None), |_| Err::<(), _>("busy"));
    assert_eq!(rejected, Err("busy"));
    assert_eq!(
        app.view("").status(),
        FeedViewStatus::Loading { retained: true }
    );
    assert_eq!(app.view("").selected().unwrap().identity, selected);
    assert_eq!(app.anchor, anchor);
    assert_eq!(app.articles().len(), 2);
    assert_eq!(
        app.apply(&pending, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(app.anchor, anchor);
    assert_eq!(app.view("").selected().unwrap().identity, selected);
}

#[test]
fn invalid_query_or_exhausted_generation_does_not_submit_work() {
    let mut app = FeedApplication::default();
    let valid = query("node-a", "a", None);
    let mut invalid = valid.clone();
    invalid.sources.clear();
    let mut called = false;
    assert_eq!(
        app.start_with_admission(invalid, |_| {
            called = true;
            Ok::<_, ()>(())
        }),
        Ok(None)
    );
    app.generation = u64::MAX;
    assert_eq!(
        app.start_with_admission(valid, |_| {
            called = true;
            Ok::<_, ()>(())
        }),
        Ok(None)
    );
    assert!(!called);
    assert_eq!(app.view("").status(), FeedViewStatus::Idle);
}

#[test]
fn clear_current_fences_pending_results_and_preserves_scoped_snapshots() {
    let mut app = FeedApplication::default();
    let current = query("node-a", "a", None);
    let first = app.start(current.clone()).unwrap();
    app.apply(&first, Ok(vec![article("a", "first", 30)]));
    let selected = app.articles()[0].identity;
    app.selection = Some(selected);
    app.anchor = Some(FeedAnchor {
        article: selected,
        offset_px: 5,
    });
    let failed = app.start(current.clone()).unwrap();
    app.apply(&failed, Err(FeedFailure::Http(503).into()));
    let pending = app.start(current.clone()).unwrap();

    app.clear_current();
    assert_eq!(app.view("").status(), FeedViewStatus::Idle);
    assert!(app.articles().is_empty());
    assert!(app.view("").diagnostics().is_empty());
    assert_eq!(app.selection, None);
    assert_eq!(app.anchor, None);
    assert_eq!(app.apply(&pending, Ok(vec![])), FeedApply::Rejected);

    let revisit = app.start(current).unwrap();
    assert!(revisit.generation() > pending.generation());
    assert_eq!(app.articles()[0].identity, selected);
    assert_eq!(app.selection, None);
    assert_eq!(app.apply(&pending, Ok(vec![])), FeedApply::Rejected);
    assert_eq!(app.apply(&revisit, Ok(vec![])), FeedApply::Applied);
}

#[test]
fn current_query_tracks_admission_even_without_a_snapshot() {
    let mut app = FeedApplication::default();
    assert!(app.current_query().is_none());
    let first = query("node-a", "a", Some(100));
    let ticket = app.start(first.clone()).unwrap();
    assert_eq!(app.current_query(), Some(&first));
    app.apply(&ticket, Err(FeedFailure::Http(503).into()));
    assert_eq!(app.current_query(), Some(&first));

    let second = query("node-a", "b", None);
    let ticket = app.start(second.clone()).unwrap();
    app.apply(&ticket, Ok(vec![]));
    app.cancel();
    assert_eq!(app.current_query(), Some(&second));
    let rejected = app.start_with_admission(first, |_| Err::<(), _>("busy"));
    assert_eq!(rejected, Err("busy"));
    assert_eq!(app.current_query(), Some(&second));
    app.clear_current();
    assert!(app.current_query().is_none());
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

#[test]
fn switching_to_cached_query_restores_anchor_before_refresh_or_failure() {
    let mut app = FeedApplication::default();
    let cached = query("node-a", "a", Some(10));
    let all = query("node-a", "a", None);
    let ticket = app.start(cached.clone()).unwrap();
    app.apply(
        &ticket,
        Ok(vec![
            article("a", "first", 50),
            article("a", "second", 40),
            article("a", "fifth", 10),
        ]),
    );
    let ticket = app.start(all).unwrap();
    app.apply(
        &ticket,
        Ok(vec![
            article("a", "first", 50),
            article("a", "second", 40),
            article("a", "third", 30),
            article("a", "fourth", 20),
            article("a", "fifth", 10),
        ]),
    );
    let second = app.articles()[1].identity;
    let third = app.articles()[2].identity;
    app.selection = Some(second);
    app.anchor = Some(FeedAnchor {
        article: third,
        offset_px: 17,
    });

    let refresh = app.start(cached).unwrap();
    let restored = Some(FeedAnchor {
        article: second,
        offset_px: 0,
    });
    assert_eq!(app.anchor, restored);
    assert_eq!(app.view("").anchor(app.anchor.unwrap()).unwrap().row, 1);
    assert_eq!(app.view("").selected().unwrap().identity, second);
    assert_eq!(
        app.apply(&refresh, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(app.anchor, restored);
    assert_eq!(app.view("").anchor(app.anchor.unwrap()).unwrap().row, 1);
}

#[test]
fn refresh_uses_position_in_displayed_cached_query_after_switch() {
    let mut app = FeedApplication::default();
    let cached = query("node-a", "a", Some(10));
    let all = query("node-a", "a", None);
    let ticket = app.start(cached.clone()).unwrap();
    app.apply(
        &ticket,
        Ok(vec![
            article("a", "first", 50),
            article("a", "cached-only", 40),
            article("a", "last", 10),
        ]),
    );
    let ticket = app.start(all).unwrap();
    app.apply(
        &ticket,
        Ok(vec![
            article("a", "first", 50),
            article("a", "all-only", 30),
            article("a", "last", 10),
        ]),
    );
    let first = app.articles()[0].identity;
    app.anchor = Some(FeedAnchor {
        article: first,
        offset_px: 13,
    });

    let refresh = app.start(cached).unwrap();
    assert_eq!(app.anchor.unwrap().offset_px, 13);
    app.anchor = Some(FeedAnchor {
        article: app.articles()[1].identity,
        offset_px: 7,
    });
    app.apply(
        &refresh,
        Ok(vec![article("a", "first", 50), article("a", "last", 10)]),
    );
    assert_eq!(
        app.anchor,
        Some(FeedAnchor {
            article: first,
            offset_px: 0,
        })
    );
}

#[test]
fn scope_fields_are_bounded_and_redacted() {
    assert!(FeedScope::new("", "account", "profile").is_none());
    assert!(FeedScope::new("node", " ", "profile").is_none());
    assert!(FeedScope::new("node", "account", "profile\n").is_none());
    assert!(FeedScope::new("node", "account", "x".repeat(257)).is_none());
    let scope = FeedScope::new("node-secret", "account-secret", "profile-secret").unwrap();
    let debug = format!("{scope:?}");
    assert!(!debug.contains("secret"));
    assert_ne!(
        FeedScope::new("a", "bc", "d"),
        FeedScope::new("ab", "c", "d")
    );
}

#[test]
fn each_scope_field_fences_snapshots_positions_and_diagnostics() {
    let original = query("node-a", "a", None);
    for scope in [
        FeedScope::new("node-b", "account", "profile").unwrap(),
        FeedScope::new("node-a", "other-account", "profile").unwrap(),
        FeedScope::new("node-a", "account", "other-profile").unwrap(),
    ] {
        let mut app = FeedApplication::default();
        let first = app.start(original.clone()).unwrap();
        assert_eq!(
            app.apply(&first, Ok(vec![article("a", "first", 30)])),
            FeedApply::Applied
        );
        let id = app.articles()[0].identity;
        app.selection = Some(id);
        app.anchor = Some(FeedAnchor {
            article: id,
            offset_px: 9,
        });
        let failed = app.start(original.clone()).unwrap();
        app.apply(&failed, Err(FeedFailure::Http(503).into()));
        let old = app.start(original.clone()).unwrap();
        let changed = app
            .start(FeedQuery {
                scope,
                ..original.clone()
            })
            .unwrap();
        assert!(app.articles().is_empty());
        assert_eq!(app.selection, None);
        assert_eq!(app.anchor, None);
        assert_eq!(
            app.view("").status(),
            FeedViewStatus::Loading { retained: false }
        );
        assert!(app.view("").diagnostics().is_empty());
        assert_eq!(
            app.apply(&old, Ok(vec![article("a", "first", 30)])),
            FeedApply::Rejected
        );
        app.cancel();
        assert_eq!(app.apply(&changed, Ok(vec![])), FeedApply::Rejected);
        let back = app.start(original.clone()).unwrap();
        assert_eq!(app.articles()[0].identity, id);
        assert_eq!(app.selection, None);
        assert_eq!(app.apply(&old, Ok(vec![])), FeedApply::Rejected);
        assert_eq!(app.apply(&back, Ok(vec![])), FeedApply::Applied);
    }
}
