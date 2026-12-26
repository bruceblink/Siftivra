use std::collections::BTreeMap;
use std::sync::Arc;

use super::{article, query};
use crate::vnext::feed::{
    FeedAnchor, FeedApplication, FeedApply, FeedCatalog, FeedColumn, FeedFailure,
    FeedSourceClassification, FeedSourceType, FeedViewStatus, VisibleAnchor,
};

fn catalog(column: &str, source_type: FeedSourceType) -> Arc<FeedCatalog> {
    Arc::new(FeedCatalog {
        columns: BTreeMap::from([(column.into(), format!("{column} name"))]),
        sources: BTreeMap::from([(
            "a".into(),
            FeedSourceClassification {
                column: FeedColumn::Named(column.into()),
                source_type,
            },
        )]),
    })
}

#[test]
fn catalog_belongs_to_the_exact_snapshot_and_survives_failure() {
    let mut app = FeedApplication::default();
    let first_query = query("node-a", "a", None);
    let first = app.start(first_query.clone()).unwrap();
    let first_catalog = catalog("tech", FeedSourceType::Normal);
    assert_eq!(
        app.apply_with_catalog(
            &first,
            Ok(vec![article("a", "first", 10)]),
            first_catalog.clone()
        ),
        FeedApply::Applied
    );
    let second = app.start(query("node-b", "a", None)).unwrap();
    assert!(app.displayed_catalog().is_none());
    assert_eq!(
        app.apply_with_catalog(
            &second,
            Err(FeedFailure::Http(503).into()),
            catalog("other", FeedSourceType::Realtime)
        ),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert!(app.displayed_catalog().is_none());
    let back = app.start(first_query).unwrap();
    assert_eq!(
        app.displayed_catalog().unwrap().columns,
        first_catalog.columns
    );
    assert_eq!(
        app.apply_with_catalog(
            &back,
            Err(FeedFailure::Http(503).into()),
            catalog("other", FeedSourceType::Realtime)
        ),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(
        app.displayed_catalog().unwrap().columns,
        first_catalog.columns
    );
    assert_eq!(
        app.apply_with_catalog(
            &second,
            Ok(vec![]),
            catalog("other", FeedSourceType::Realtime)
        ),
        FeedApply::Rejected
    );
    assert_eq!(
        app.displayed_catalog().unwrap().columns,
        first_catalog.columns
    );
}

#[test]
fn filters_use_the_representative_and_search_all_observations() {
    let mut app = FeedApplication::default();
    let mut requested = query("node-a", "a", None);
    requested.sources.extend(["b".into(), "missing".into()]);
    let ticket = app.start(requested).unwrap();
    let mut shared_a = article("a", "shared", 30);
    shared_a.title = "Primary".into();
    let mut shared_b = article("b", "shared", 20);
    shared_b.title = "Secondary match".into();
    let rows = vec![
        shared_b,
        article("missing", "unknown", 10),
        shared_a,
        article("b", "other", 25),
    ];
    let mut metadata = (*catalog("tech", FeedSourceType::Normal)).clone();
    metadata.sources.insert(
        "b".into(),
        FeedSourceClassification {
            column: FeedColumn::Uncategorized,
            source_type: FeedSourceType::Realtime,
        },
    );
    assert_eq!(
        app.apply_with_catalog(&ticket, Ok(rows), Arc::new(metadata)),
        FeedApply::Applied
    );
    let shared = app.articles()[0].identity;
    let tech = FeedColumn::Named("tech".into());
    assert_eq!(
        app.view_filtered("secondary", Some(&tech), Some(FeedSourceType::Normal))
            .articles()
            .count(),
        1
    );
    assert_eq!(
        app.view_filtered(
            "secondary",
            Some(&FeedColumn::Uncategorized),
            Some(FeedSourceType::Realtime)
        )
        .articles()
        .count(),
        0
    );
    assert_eq!(
        app.view_filtered(
            "",
            Some(&FeedColumn::Unknown),
            Some(FeedSourceType::Unknown)
        )
        .articles()
        .count(),
        1
    );
    assert!(app.select_visible_filtered(
        "secondary",
        Some(&tech),
        Some(FeedSourceType::Normal),
        shared
    ));
    assert_eq!(
        app.view_filtered("secondary", Some(&tech), Some(FeedSourceType::Normal))
            .selected()
            .unwrap()
            .observations
            .len(),
        2
    );
    assert!(!app.select_visible_filtered("", Some(&FeedColumn::Uncategorized), None, shared));
    assert!(
        app.view_filtered("", Some(&FeedColumn::Uncategorized), None)
            .selected()
            .is_none()
    );
    assert_eq!(
        app.view_filtered("absent", None, None).status(),
        FeedViewStatus::Ready { empty: false }
    );
    assert_eq!(
        app.view_filtered("", Some(&FeedColumn::Uncategorized), None)
            .anchor(FeedAnchor {
                article: shared,
                offset_px: 8
            }),
        Some(VisibleAnchor {
            row: 0,
            offset_px: 0
        })
    );
    assert_eq!(
        app.view_filtered("", Some(&tech), None).anchor(FeedAnchor {
            article: shared,
            offset_px: 8
        }),
        Some(VisibleAnchor {
            row: 0,
            offset_px: 8
        })
    );
    assert!(app.retain_visible_selection("", Some(&FeedColumn::Uncategorized), None));
    assert!(!app.retain_visible_selection("", None, None));
    assert!(app.view("").selected().is_none());
}

#[test]
fn legacy_apply_has_an_empty_catalog_and_successful_empty_is_distinct() {
    let mut app = FeedApplication::default();
    let ticket = app.start(query("node-a", "a", None)).unwrap();
    assert_eq!(
        app.apply(&ticket, Ok(vec![article("a", "first", 10)])),
        FeedApply::Applied
    );
    assert!(app.displayed_catalog().unwrap().sources.is_empty());
    assert_eq!(
        app.view_filtered("", None, Some(FeedSourceType::Unknown))
            .articles()
            .count(),
        1
    );
    let retry = app.start(query("node-a", "a", None)).unwrap();
    assert_eq!(
        app.apply_with_catalog(&retry, Ok(vec![]), catalog("tech", FeedSourceType::Normal)),
        FeedApply::Applied
    );
    assert_eq!(
        app.view_filtered("", None, Some(FeedSourceType::Normal))
            .status(),
        FeedViewStatus::Ready { empty: true }
    );
}
