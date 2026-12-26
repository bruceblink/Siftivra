//! Synthetic routes shared by connection and worker tests.

use serde_json::json;

use crate::{FIXTURE_BASE_URL, FixtureTransport};

pub(super) fn endpoint() -> &'static str {
    FIXTURE_BASE_URL
}

pub(super) fn transport(node_id: &str) -> FixtureTransport {
    let node = json!({
        "data": {
            "node": {"id": node_id, "name": "Synthetic node", "version": "1"},
            "apiBasePath": "/api",
            "endpoints": {"node": "/api/v1/node", "sources": "/api/v1/sources",
                "sourceBatch": "/api/v1/sources/batch", "articleSearch": "/api/v1/articles/search"}
        }, "meta": {"generatedAt": 1797000000000_u64}, "errors": []
    });
    let source = |id: &str, disabled: bool| {
        json!({
            "id": id, "name": id, "interval": 120, "color": "#123456", "type": "normal", "disabled": disabled
        })
    };
    let catalog = json!({
        "data": {"sources": [source("a", false), source("b", true)], "columns": []},
        "meta": {"generatedAt": 1797000000000_u64, "sourceCount": 2, "disabledCount": 1,
            "redirectCount": 0, "columnCount": 0}, "errors": []
    });
    let batch = json!({
        "data": [{"id": "a", "status": "success", "updatedTime": 1797000000000_u64,
            "items": [{"id": "1", "title": "Synthetic article", "url": "https://example.test/a"}]}],
        "meta": {"generatedAt": 1797000000000_u64, "requestedSourceCount": 1, "resolvedSourceCount": 1,
            "partial": false, "omittedSourceIds": [], "itemCount": 1, "unfilteredItemCount": 1,
            "filters": {"sourceIds": ["a"], "columns": [], "types": [], "limit": 20}}, "errors": []
    });
    FixtureTransport::new()
        .node(serde_json::to_vec(&node).unwrap())
        .sources(serde_json::to_vec(&catalog).unwrap())
        .batch(serde_json::to_vec(&batch).unwrap())
}
