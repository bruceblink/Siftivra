use serde_json::json;
use siftivra_contract::SourceResponse;
use siftivra_core::feed::{ApplyOutcome, Reducer, SourceResult};

use super::source_items_to_feed;

fn source(id: &str, published: serde_json::Value, updated: &str) -> SourceResponse {
    serde_json::from_value(json!({
        "id": id, "status": "success", "name": id, "updatedTime": updated,
        "items": [{"id": id, "title": id, "url": "https://example.test/story", "pubDate": published}]
    }))
    .unwrap()
}

#[test]
fn representative_uses_source_update_when_publication_is_missing() {
    let sources = [
        source(
            "older",
            json!("2026-12-19T01:00:00Z"),
            "2026-12-21T01:00:00Z",
        ),
        source("newer", serde_json::Value::Null, "2026-12-20T01:00:00Z"),
    ];
    let mut reducer = Reducer::default();
    assert_eq!(
        reducer.apply_source_batches(
            "scope",
            sources.map(|source| vec![SourceResult::complete(source_items_to_feed(source))])
        ),
        ApplyOutcome::Applied
    );
    let item = &reducer.snapshot("scope").unwrap().items()[0];
    assert_eq!(item.id, "newer");
    assert_eq!(item.representative_source_id.as_deref(), Some("newer"));
    assert_eq!(item.source_ids.len(), 2);
}
