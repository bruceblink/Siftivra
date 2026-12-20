use std::collections::BTreeMap;

use siftivra_api::{
    DEFAULT_RESPONSE_BODY_LIMIT, DecodeError, HttpResponse, RequestId, decode_batch, decode_node,
    decode_source_items, decode_sources,
};
use siftivra_contract::ValidationError;

fn response(request_id: u64, status: u16, body: impl AsRef<[u8]>) -> HttpResponse {
    HttpResponse {
        request_id: RequestId::new(request_id),
        status,
        headers: BTreeMap::new(),
        body: body.as_ref().to_vec(),
    }
}

fn valid_batch_body() -> &'static [u8] {
    br#"{
        "data": [{
            "id": "rss",
            "status": "success",
            "updatedTime": 1780000000000,
            "items": [{
                "id": 123,
                "title": "A useful article",
                "url": "https://example.test/article-1",
                "pubDate": "2026-12-20T00:00:00Z"
            }]
        }],
        "meta": {
            "generatedAt": 1780000000000,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 1,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 1,
            "unfilteredItemCount": 1,
            "filters": {
                "sourceIds": ["rss"],
                "columns": [],
                "types": [],
                "since": 1780000000000,
                "limit": 20
            }
        },
        "errors": []
    }"#
}

#[test]
fn valid_batch_is_decoded_and_validated_before_return() {
    let decoded = decode_batch(response(1, 200, valid_batch_body())).expect("valid batch");

    assert_eq!(decoded.data.len(), 1);
    assert_eq!(decoded.data[0].id, "rss");
    assert_eq!(decoded.data[0].items.len(), 1);
}

#[test]
fn malformed_json_returns_an_invalid_json_decode_error() {
    let error = decode_batch(response(2, 200, br#"{"data":"#)).unwrap_err();

    assert!(matches!(
        error,
        DecodeError::InvalidJson { request_id, .. } if request_id == RequestId::new(2)
    ));
}

#[test]
fn contract_violation_returns_a_contract_decode_error() {
    let body = String::from_utf8(valid_batch_body().to_vec())
        .expect("batch fixture is UTF-8")
        .replace("https://example.test/article-1", "javascript:alert(1)");
    let error = decode_batch(response(3, 200, body.as_bytes())).unwrap_err();

    assert_eq!(
        error,
        DecodeError::ContractViolation {
            request_id: RequestId::new(3),
            error: ValidationError::InvalidItemUrl,
        }
    );
}

#[test]
fn non_success_status_is_rejected_before_json_decode() {
    let error = decode_batch(response(4, 503, b"not-json")).unwrap_err();

    assert_eq!(
        error,
        DecodeError::UnexpectedStatus {
            request_id: RequestId::new(4),
            status: 503,
        }
    );
}

#[test]
fn empty_body_is_rejected_before_json_decode() {
    let error = decode_batch(response(5, 204, [])).unwrap_err();

    assert_eq!(
        error,
        DecodeError::EmptyBody {
            request_id: RequestId::new(5),
        }
    );
}

#[test]
fn oversized_body_is_rejected_before_json_decode() {
    let body = vec![b'x'; DEFAULT_RESPONSE_BODY_LIMIT + 1];
    let error = decode_batch(response(6, 200, body)).unwrap_err();

    assert_eq!(
        error,
        DecodeError::BodyTooLarge {
            request_id: RequestId::new(6),
            limit: DEFAULT_RESPONSE_BODY_LIMIT,
            actual: DEFAULT_RESPONSE_BODY_LIMIT + 1,
        }
    );
}

#[test]
fn all_discovery_entry_points_use_the_same_decode_boundary() {
    let node = response(
        7,
        200,
        br#"{
            "data": {
                "node": {
                    "id": "node-a",
                    "name": "LatestNews",
                    "version": "1.0.0",
                    "homepage": "https://news.example.test"
                },
                "apiBasePath": "/api/v1",
                "endpoints": {},
                "connections": null,
                "sources": [],
                "columns": []
            },
            "meta": {"generatedAt": 1780000000000},
            "errors": []
        }"#,
    );
    let sources = response(
        8,
        200,
        br#"{
            "data": {
                "sources": [{
                    "id": "rss",
                    "name": "Example source",
                    "interval": 60,
                    "color": "primary",
                    "type": "normal",
                    "disabled": false,
                    "column": null,
                    "columnName": null,
                    "title": null,
                    "description": null,
                    "home": "https://example.test",
                    "redirectTo": null,
                    "disableReason": null
                }],
                "columns": []
            },
            "meta": {
                "generatedAt": 1780000000000,
                "sourceCount": 1,
                "redirectCount": 0,
                "disabledCount": 0,
                "columnCount": 0
            },
            "errors": []
        }"#,
    );
    let source_items = response(
        9,
        200,
        br#"{
            "data": {
                "id": "rss",
                "status": "empty",
                "updatedTime": 1780000000000,
                "items": []
            },
            "meta": {
                "generatedAt": 1780000000000,
                "sourceId": "rss",
                "status": "empty",
                "itemCount": 0,
                "unfilteredItemCount": 0,
                "limit": 20
            },
            "errors": []
        }"#,
    );

    assert_eq!(
        decode_node(node).expect("valid node").data.node.id,
        "node-a"
    );
    assert_eq!(
        decode_sources(&sources)
            .expect("valid sources")
            .data
            .sources
            .len(),
        1
    );
    assert_eq!(
        decode_source_items(source_items)
            .expect("valid source items")
            .data
            .id,
        "rss"
    );
}

#[test]
fn decode_error_display_includes_request_and_failure_kind() {
    let error = decode_batch(response(10, 500, b"error")).unwrap_err();

    assert_eq!(
        error.to_string(),
        "request 10 returned HTTP 500; expected a 2xx response"
    );
}
