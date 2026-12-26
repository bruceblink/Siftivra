use std::collections::BTreeMap;
use std::sync::Arc;

use super::{article, query};
use crate::vnext::CanonicalArticleUrl;
use crate::vnext::feed::{
    FeedAnchor, FeedApplication, FeedApply, FeedCatalog, FeedColumn, FeedFailure, FeedNewItems,
    FeedQuery, FeedSourceClassification, FeedSourceType,
};

fn refresh(app: &mut FeedApplication, query: &FeedQuery, names: &[&str]) {
    let ticket = app.start(query.clone()).unwrap();
    let rows = names
        .iter()
        .enumerate()
        .map(|(index, name)| article("a", name, 20_000 - index as u64))
        .collect();
    assert_eq!(app.apply(&ticket, Ok(rows)), FeedApply::Applied);
}

fn notice(app: &FeedApplication) -> FeedNewItems {
    app.view("").new_items()
}

#[test]
fn notice_tracks_new_identities_until_acknowledged_without_moving_selection() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    refresh(&mut app, &query, &["one", "two"]);
    assert_eq!(notice(&app), FeedNewItems::default());
    let selected = app.articles()[1].identity;
    let anchor = FeedAnchor {
        article: selected,
        offset_px: 17,
    };
    app.selection = Some(selected);
    app.anchor = Some(anchor);

    refresh(&mut app, &query, &["three", "one", "two"]);
    assert_eq!(notice(&app).count, 1);
    assert_eq!(app.selection, Some(selected));
    assert_eq!(app.anchor, Some(anchor));
    refresh(&mut app, &query, &["three", "one", "two"]);
    assert_eq!(notice(&app).count, 1);
    let first = app.articles()[0].identity;
    assert_eq!(
        app.acknowledge_new_items(),
        Some(FeedAnchor {
            article: first,
            offset_px: 0
        })
    );
    assert_eq!(
        app.anchor,
        Some(FeedAnchor {
            article: first,
            offset_px: 0
        })
    );
    assert_eq!(app.selection, Some(selected));
    assert_eq!(notice(&app).count, 0);
    assert_eq!(app.acknowledge_new_items(), None);
}

#[test]
fn removed_reappearing_and_duplicate_articles_do_not_recount() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    refresh(&mut app, &query, &["one", "two"]);
    let ticket = app.start(query.clone()).unwrap();
    let mut duplicate = article("a", "other-id", 200);
    duplicate.canonical_url = CanonicalArticleUrl::parse("https://example.test/one").unwrap();
    duplicate.original_url = "https://example.test/one".into();
    assert_eq!(
        app.apply(&ticket, Ok(vec![duplicate, article("a", "three", 100)])),
        FeedApply::Applied
    );
    assert_eq!(notice(&app).count, 1);
    refresh(&mut app, &query, &["one", "two"]);
    assert_eq!(notice(&app).count, 0);
    refresh(&mut app, &query, &["one", "two", "three"]);
    assert_eq!(notice(&app).count, 0);
}

#[test]
fn failures_empty_and_scope_changes_do_not_create_notices() {
    let mut app = FeedApplication::default();
    let query_a = query("node-a", "a", None);
    refresh(&mut app, &query_a, &["one"]);
    refresh(&mut app, &query_a, &["two", "one"]);
    let rejected = app.start_with_admission(query("node-b", "a", None), |_| Err::<(), _>("busy"));
    assert_eq!(rejected, Err("busy"));
    assert_eq!(notice(&app).count, 1);
    let stale_ticket = app.start(query_a.clone()).unwrap();
    let current = app.start(query_a.clone()).unwrap();
    assert_eq!(app.apply(&stale_ticket, Ok(vec![])), FeedApply::Rejected);
    assert_eq!(
        app.apply(&current, Err(FeedFailure::Http(503).into())),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(notice(&app).count, 1);
    let partial = app.start(query_a.clone()).unwrap();
    app.apply(&partial, Err(FeedFailure::Partial.into()));
    assert_eq!(notice(&app).count, 1);
    let stale = app.start(query_a.clone()).unwrap();
    app.apply(&stale, Err(FeedFailure::Stale.into()));
    assert_eq!(notice(&app).count, 0);
    refresh(&mut app, &query_a, &["three", "two", "one"]);
    assert_eq!(notice(&app).count, 0);
    refresh(&mut app, &query_a, &[]);
    refresh(&mut app, &query_a, &["four"]);
    assert_eq!(notice(&app).count, 0);
    refresh(&mut app, &query_a, &["five", "four"]);
    assert_eq!(notice(&app).count, 1);
    refresh(&mut app, &query("node-b", "a", None), &["six"]);
    assert_eq!(notice(&app).count, 0);
    refresh(&mut app, &query_a, &["seven"]);
    assert_eq!(notice(&app).count, 0);
    app.clear_current();
    assert_eq!(notice(&app).count, 0);
}

#[test]
fn filters_are_normalized_and_count_only_visible_articles() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    let catalog = Arc::new(FeedCatalog {
        columns: BTreeMap::new(),
        sources: BTreeMap::from([(
            "a".into(),
            FeedSourceClassification {
                column: FeedColumn::Named("tech".into()),
                source_type: FeedSourceType::Normal,
            },
        )]),
    });
    let tech = FeedColumn::Named("tech".into());
    assert!(app.set_notice_filters("  TWO ", Some(&tech), Some(FeedSourceType::Normal)));
    assert!(!app.set_notice_filters("two", Some(&tech), Some(FeedSourceType::Normal)));
    for names in [vec!["one"], vec!["two", "one", "three"]] {
        let ticket = app.start(query.clone()).unwrap();
        let rows = names.iter().map(|name| article("a", name, 100)).collect();
        assert_eq!(
            app.apply_with_catalog(&ticket, Ok(rows), catalog.clone()),
            FeedApply::Applied
        );
    }
    assert_eq!(
        app.view_filtered("two", Some(&tech), Some(FeedSourceType::Normal))
            .new_items()
            .count,
        1
    );
    assert_eq!(app.view("").new_items().count, 0);
    assert!(app.set_notice_filters("", Some(&tech), None));
    assert_eq!(
        app.view_filtered("", Some(&tech), None).new_items().count,
        0
    );
    assert!(!app.set_notice_filters("  ", Some(&tech), None));
}

#[test]
fn filter_changes_seed_a_new_baseline_and_do_not_reopen_old_notices() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    refresh(&mut app, &query, &["one"]);
    refresh(&mut app, &query, &["two", "one"]);
    assert_eq!(notice(&app).count, 1);
    assert!(app.set_notice_filters("two", None, None));
    assert_eq!(app.view("two").new_items().count, 0);
    assert!(app.set_notice_filters("", None, None));
    refresh(&mut app, &query, &["three", "two", "one"]);
    assert_eq!(notice(&app).count, 0);
    refresh(&mut app, &query, &["four", "three", "two", "one"]);
    assert_eq!(notice(&app).count, 1);
}

#[test]
fn tracking_stops_at_the_limit_and_preserves_a_lower_bound() {
    let mut app = FeedApplication::default();
    let query = query("node-a", "a", None);
    let names: Vec<String> = (0..10_002)
        .map(|index| format!("item-{index:05}"))
        .collect();
    let initial: Vec<&str> = names[..10_000].iter().map(String::as_str).collect();
    refresh(&mut app, &query, &initial);
    assert!(!notice(&app).tracking_limited);
    let all: Vec<&str> = names.iter().map(String::as_str).collect();
    refresh(&mut app, &query, &all);
    assert_eq!(
        notice(&app),
        FeedNewItems {
            count: 2,
            tracking_limited: true
        }
    );
    let anchor = app.acknowledge_new_items().unwrap();
    assert_eq!(anchor.offset_px, 0);
    assert_eq!(
        notice(&app),
        FeedNewItems {
            count: 0,
            tracking_limited: true
        }
    );
    refresh(&mut app, &query, &all);
    assert_eq!(
        notice(&app),
        FeedNewItems {
            count: 0,
            tracking_limited: true
        }
    );
}
