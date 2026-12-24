use serde_json::{Value, json};

use super::super::source_directory;
use crate::feed::FIXTURE_REMOTE_BATCH_JSON;

pub(super) fn response(path: &str, node: usize, request: &Value) -> Value {
    let (name, source) = match node {
        0 => ("a", "source-a"),
        6 => ("a", "source-b"),
        _ => ("b", "source-b"),
    };
    match path {
        "/api/v1/node" => node_response(name, node),
        "/api/v1/sources" => catalog_response(name, source, node),
        "/api/v1/sources/batch" => {
            let ids = request["sources"].as_array().unwrap();
            if node == 8 {
                return json!({
                    "data": [],
                    "meta": {
                        "generatedAt": 1797735600000_u64, "requestedSourceCount": ids.len(),
                        "resolvedSourceCount": 0, "partial": true, "omittedSourceIds": ids,
                        "itemCount": 0, "unfilteredItemCount": 0,
                        "filters": {"sourceIds": ids, "columns": [], "types": [], "limit": 20}
                    },
                    "errors": [{"code": "SOURCE_ERROR", "sourceId": ids[0], "message": "unavailable"}]
                });
            }
            let mut batch: Value = serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).unwrap();
            batch["data"][0]["id"] = ids[0].clone();
            batch["data"][0]["items"] = json!([{
                "id": "shared-article", "title": format!("Article {name}"),
                "url": "https://example.test/shared", "pubDate": "2026-12-20T02:45:00Z"
            }]);
            batch["meta"]["filters"]["sourceIds"] = json!(ids);
            batch["meta"]["itemCount"] = json!(1);
            batch["meta"]["unfilteredItemCount"] = json!(1);
            batch
        }
        "/api/v1/articles/search" => json!({
            "data": {
                "status": "ok", "searchMode": "fts", "query": "rust",
                "items": [{
                    "articleKey": "shared-article", "canonicalUrl": "https://example.test/shared",
                    "title": format!("Article {name}"), "eventId": "event-1", "sourceIds": [source],
                    "item": {"id": "shared-article", "title": format!("Article {name}"), "url": "https://example.test/shared"}
                }]
            },
            "meta": {"generatedAt": 1780000000000_u64, "itemCount": 1, "sourceId": null, "since": null, "limit": 20},
            "errors": []
        }),
        "/api/v1/events/event-1" => json!({
            "data": {
                "eventId": "event-1", "canonicalEventId": "canonical-event",
                "registeredAt": 1780000000000_u64,
                "items": [{
                    "articleKey": "event-row-1", "canonicalUrl": "https://example.test/event-row-1",
                    "title": format!("Event {name}"), "sourceIds": [source],
                    "item": {"id": "event-row-1", "title": format!("Event {name}"), "url": "https://example.test/event-row-1"}
                }]
            },
            "meta": {"generatedAt": 1780000000000_u64, "itemCount": 1, "limit": 30, "nextCursor": "event-row-1"},
            "errors": []
        }),
        _ => json!({"error": "unexpected route"}),
    }
}

fn node_response(name: &str, node: usize) -> Value {
    let mut manifest = json!({
    "data": {
        "node": {"id": format!("node-{name}"), "name": "LatestNews", "version": "1"},
        "apiBasePath": "/api",
        "endpoints": {
            "node": "/api/v1/node", "sources": "/api/v1/sources",
            "sourceBatch": "/api/v1/sources/batch",
            "articleSearch": "/api/v1/articles/search",
            "articleEvent": "/api/v1/events/{eventId}"
        }
    },
    "meta": {"generatedAt": 1780000000000_u64}, "errors": []
    });
    if node == 5 {
        manifest["data"]["endpoints"]
            .as_object_mut()
            .unwrap()
            .remove("articleEvent");
    }
    manifest
}

fn catalog_response(name: &str, source: &str, node: usize) -> Value {
    let mut catalog: Value = serde_json::from_slice(&source_directory::catalog()).unwrap();
    if node == 4 {
        catalog["data"]["sources"] = json!([]);
        catalog["meta"]["sourceCount"] = json!(0);
        return catalog;
    }
    catalog["data"]["sources"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    catalog["data"]["sources"][0]["id"] = json!(source);
    catalog["data"]["sources"][0]["name"] = json!(source);
    catalog["data"]["sources"][0]["title"] = json!(source);
    catalog["data"]["sources"][0]["column"] = json!(format!("column-{name}"));
    catalog["data"]["sources"][0]["columnName"] = json!(format!("Column {name}"));
    catalog["data"]["columns"] = json!([{
        "id": format!("column-{name}"), "name": format!("Column {name}"),
        "sourceIds": [source]
    }]);
    if node == 9 {
        catalog["data"]["sources"][0]["column"] = Value::Null;
        catalog["data"]["sources"][0]["columnName"] = Value::Null;
    }
    match node {
        10 => {
            catalog["data"]["columns"] = json!([
                {"id": "column-b", "name": "B", "sourceIds": [source]},
                {"id": "column-b", "name": "B", "sourceIds": []}
            ]);
        }
        11 => catalog["data"]["columns"][0]["sourceIds"] = json!([source, source]),
        12 => catalog["data"]["columns"][0]["sourceIds"] = json!(["missing-source"]),
        13 => {
            catalog["data"]["sources"][0]["redirectTo"] = json!("missing-source");
            catalog["meta"]["redirectCount"] = json!(1);
        }
        14 => catalog["meta"]["redirectCount"] = json!(1),
        15 => catalog["meta"]["disabledCount"] = json!(1),
        16 => {
            let mut alias = catalog["data"]["sources"][0].clone();
            alias["id"] = json!("redirect-alias");
            alias["redirectTo"] = json!(source);
            alias["disabled"] = json!(true);
            catalog["data"]["sources"]
                .as_array_mut()
                .unwrap()
                .push(alias);
            catalog["data"]["columns"][0]["sourceIds"] = json!([source, "redirect-alias"]);
            catalog["meta"]["sourceCount"] = json!(2);
            catalog["meta"]["redirectCount"] = json!(1);
            catalog["meta"]["disabledCount"] = json!(1);
        }
        17 => {
            catalog["data"]["sources"][0]["redirectTo"] = json!(source);
            catalog["meta"]["redirectCount"] = json!(1);
        }
        _ => {}
    }
    catalog["meta"]["sourceCount"] = json!(1);
    catalog["meta"]["columnCount"] = json!(1);
    if node == 10 {
        catalog["meta"]["columnCount"] = json!(2);
    }
    if node == 16 {
        catalog["meta"]["sourceCount"] = json!(2);
    }
    catalog
}
