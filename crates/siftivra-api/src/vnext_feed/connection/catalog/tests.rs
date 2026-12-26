use serde_json::json;
use siftivra_contract::{
    SourceMetadataColumn, SourceMetadataItem, SourcesData, canonical_batch_source_id,
};
use siftivra_core::vnext::feed::{FeedColumn, FeedSourceClassification, FeedSourceType};

use super::classify;

fn source(id: &str, column: Option<&str>, source_type: &str, disabled: bool) -> SourceMetadataItem {
    let canonical = canonical_batch_source_id(id);
    serde_json::from_value(json!({
        "id": id, "name": id, "interval": 120, "color": "#123456",
        "type": source_type, "disabled": disabled, "column": column,
        "redirectTo": (canonical != id).then_some(canonical)
    }))
    .unwrap()
}

#[test]
fn enabled_aliases_resolve_each_field_independently_in_any_order() {
    let mut sources = vec![
        source("github", Some("tech"), "normal", false),
        source("github-trending-today", Some("tech"), "realtime", false),
        source("v2ex", Some("one"), "hottest", false),
        source("v2ex-share", Some("two"), "hottest", false),
        source("epic-free-game", Some("games"), "realtime", false),
        source("epic", Some("ignored"), "normal", true),
        source("plain", None, "future", false),
        source("disabled", Some("disabled-column"), "normal", true),
    ];
    for _ in 0..2 {
        let catalog = classify(&SourcesData {
            sources: sources.clone(),
            columns: vec![],
        });
        assert_eq!(
            catalog.sources["github-trending-today"],
            FeedSourceClassification {
                column: FeedColumn::Named("tech".into()),
                source_type: FeedSourceType::Unknown,
            }
        );
        assert_eq!(
            catalog.sources["v2ex-share"],
            FeedSourceClassification {
                column: FeedColumn::Unknown,
                source_type: FeedSourceType::Hottest,
            }
        );
        assert_eq!(
            catalog.sources["plain"],
            FeedSourceClassification {
                column: FeedColumn::Uncategorized,
                source_type: FeedSourceType::Unknown,
            }
        );
        assert_eq!(
            catalog.sources["epic-free-game"],
            FeedSourceClassification {
                column: FeedColumn::Named("games".into()),
                source_type: FeedSourceType::Realtime,
            }
        );
        assert!(!catalog.sources.contains_key("disabled"));
        sources.reverse();
    }
}

#[test]
fn labels_prefer_explicit_columns_and_reject_invalid_optional_values() {
    let mut fallback = source("fallback", Some("fallback"), "normal", false);
    fallback.column_name = Some("Research notes".into());
    let mut invalid = source("invalid", Some("bad\ncolumn"), "normal", false);
    invalid.column_name = Some("Bad label".into());
    let mut oversized = source("oversized", Some(&"x".repeat(161)), "normal", false);
    oversized.column_name = Some("Ignored".into());
    let catalog = classify(&SourcesData {
        sources: vec![
            fallback,
            invalid,
            oversized,
            source("blank", Some(" "), "normal", false),
        ],
        columns: vec![
            SourceMetadataColumn {
                id: "tech".into(),
                name: "Technology news".into(),
                source_ids: vec![],
            },
            SourceMetadataColumn {
                id: "bad id".into(),
                name: "Bad".into(),
                source_ids: vec![],
            },
            SourceMetadataColumn {
                id: "control".into(),
                name: "Bad\nname".into(),
                source_ids: vec![],
            },
            SourceMetadataColumn {
                id: "long".into(),
                name: "😀".repeat(251),
                source_ids: vec![],
            },
            SourceMetadataColumn {
                id: " ".into(),
                name: "Blank".into(),
                source_ids: vec![],
            },
        ],
    });
    assert_eq!(catalog.columns["tech"], "Technology news");
    assert_eq!(catalog.columns["fallback"], "Research notes");
    assert_eq!(catalog.columns["control"], "control");
    assert_eq!(catalog.columns["long"], "long");
    assert_eq!(catalog.columns.len(), 4);
    for id in ["invalid", "oversized", "blank"] {
        assert_eq!(catalog.sources[id].column, FeedColumn::Unknown);
    }
}
