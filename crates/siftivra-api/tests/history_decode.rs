use std::collections::BTreeMap;

use siftivra_api::{
    ARTICLE_SEARCH_PATH, DecodeError, EVENTS_PATH, HttpResponse, RequestId, decode_article_event,
    decode_article_event_page, decode_article_search, decode_article_search_page,
};
use siftivra_contract::{
    ARCHIVE_EVENT_PAGE_LIMIT, ArticleEventRequest, ArticleSearchRequest, HistoryValidationError,
};

fn response(request_id: u64, status: u16, body: impl AsRef<[u8]>) -> HttpResponse {
    HttpResponse {
        request_id: RequestId::new(request_id),
        status,
        headers: BTreeMap::new(),
        body: body.as_ref().to_vec(),
    }
}

fn search_request() -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: " rust ".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    }
}

fn item_json(key: &str) -> String {
    format!(
        r#"{{
            "articleKey": "{key}",
            "canonicalUrl": "https://example.test/{key}",
            "title": "Rust article",
            "publishedAt": 1780000000000,
            "eventId": "event",
            "sourceIds": ["rss"],
            "item": {{
                "id": "{key}",
                "title": "Rust article",
                "url": "https://example.test/{key}",
                "pubDate": 1780000000000
            }}
        }}"#
    )
}

fn search_body(status: &str, mode: &str, items: &str, item_count: usize) -> String {
    format!(
        r#"{{
            "data": {{
                "status": "{status}",
                "searchMode": "{mode}",
                "query": "rust",
                "items": [{items}]
            }},
            "meta": {{
                "generatedAt": 1780000000000,
                "itemCount": {item_count},
                "sourceId": "rss",
                "limit": 20
            }},
            "errors": []
        }}"#
    )
}

fn event_body(next_cursor: Option<&str>) -> String {
    let cursor = next_cursor.map_or_else(|| "null".to_owned(), |value| format!(r#""{value}""#));
    format!(
        r#"{{
            "data": {{
                "eventId": "event",
                "registeredAt": 1780000000000,
                "items": [{item}]
            }},
            "meta": {{
                "generatedAt": 1780000000000,
                "itemCount": 1,
                "limit": {limit},
                "nextCursor": {cursor}
            }},
            "errors": []
        }}"#,
        item = item_json("b"),
        limit = ARCHIVE_EVENT_PAGE_LIMIT,
    )
}

#[test]
fn history_paths_are_read_only_endpoint_constants() {
    assert_eq!(ARTICLE_SEARCH_PATH, "/api/v1/articles/search");
    assert_eq!(EVENTS_PATH, "/api/v1/events");
}

#[test]
fn article_search_success_and_unavailable_empty_are_decoded() {
    let request = search_request();
    let success = decode_article_search(
        response(1, 200, search_body("ok", "fts", &item_json("a"), 1)),
        &request,
    )
    .expect("valid article search");
    assert_eq!(success.data.items.len(), 1);

    let unavailable = decode_article_search(
        response(2, 200, search_body("unavailable", "unavailable", "", 0)),
        &request,
    )
    .expect("valid unavailable search");
    assert!(unavailable.data.items.is_empty());
}

#[test]
fn article_search_page_projects_bad_rows_and_keeps_raw_envelope_fail_closed() {
    let request = search_request();
    let valid = item_json("valid");
    let mut malformed: serde_json::Value =
        serde_json::from_str(&item_json("malformed")).expect("article row parses as JSON");
    malformed["canonicalUrl"] = serde_json::json!("javascript:alert(1)");
    let body = search_body("ok", "fts", &format!("{valid}, {malformed}"), 2);

    assert!(matches!(
        decode_article_search(response(20, 200, &body), &request),
        Err(DecodeError::HistoryContractViolation {
            error: HistoryValidationError::InvalidSearchItem,
            ..
        })
    ));
    let page = decode_article_search_page(response(21, 200, &body), &request)
        .expect("mixed page projects independently");
    assert_eq!(page.response.data.items.len(), 1);
    assert_eq!(page.response.data.items[0].article_key, "valid");
    assert_eq!(page.dropped_item_count, 1);

    let unavailable = search_body("unavailable", "unavailable", "", 0);
    assert!(matches!(
        decode_article_search_page(response(22, 200, unavailable), &request),
        Err(DecodeError::HistoryContractViolation {
            error: HistoryValidationError::SearchUnavailable,
            ..
        })
    ));

    let mismatched_count = search_body("ok", "fts", &valid, 0);
    assert!(matches!(
        decode_article_search_page(response(23, 200, mismatched_count), &request),
        Err(DecodeError::HistoryContractViolation {
            error: HistoryValidationError::InvalidSearchMeta,
            ..
        })
    ));
}

#[test]
fn article_event_success_is_decoded_with_cursor() {
    let request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("a".into()),
        expected_identity: None,
    };
    let decoded = decode_article_event(response(3, 200, event_body(Some("d"))), &request)
        .expect("valid article event page");

    assert_eq!(decoded.data.event_id, "event");
    assert_eq!(decoded.meta.next_cursor.as_deref(), Some("d"));
}

#[test]
fn article_event_page_projects_bad_siblings_and_keeps_raw_cursor_accounting() {
    let valid = serde_json::json!({
        "articleKey": "row-01",
        "canonicalUrl": "https://example.test/row-01",
        "title": "Registered article 01",
        "sourceIds": ["history-source"],
        "item": {
            "id": "row-01",
            "title": "Registered article 01",
            "url": "https://example.test/row-01"
        }
    });
    let invalid_url = serde_json::json!({
        "articleKey": "row-02",
        "canonicalUrl": "invalid synthetic URL",
        "title": "Registered article 02",
        "sourceIds": ["history-source"],
        "item": {
            "id": "row-02",
            "title": "Registered article 02",
            "url": "https://example.test/row-02"
        }
    });
    let missing_title = serde_json::json!({
        "articleKey": "row-03",
        "canonicalUrl": "https://example.test/row-03",
        "sourceIds": ["history-source"],
        "item": {
            "id": "row-03",
            "title": "Registered article 03",
            "url": "https://example.test/row-03"
        }
    });
    let body = serde_json::json!({
        "data": {
            "eventId": "event-browse",
            "canonicalEventId": "canonical-browse",
            "registeredAt": 1780000000000_u64,
            "items": [valid, invalid_url, missing_title]
        },
        "meta": {
            "generatedAt": 1780000000000_u64,
            "itemCount": 3,
            "limit": ARCHIVE_EVENT_PAGE_LIMIT,
            "nextCursor": "row-03"
        },
        "errors": []
    });
    let request = ArticleEventRequest {
        event_id: "event-browse".into(),
        after: None,
        expected_identity: None,
    };

    let page = decode_article_event_page(response(30, 200, body.to_string()), &request)
        .expect("a valid envelope projects its valid event row");
    assert_eq!(page.raw_item_count, 3);
    assert_eq!(page.dropped_item_count, 2);
    assert_eq!(page.rows.len(), 3);
    assert_eq!(
        page.rows
            .iter()
            .map(|row| (row.article_key.as_deref(), row.visible))
            .collect::<Vec<_>>(),
        [
            (Some("row-01"), true),
            (Some("row-02"), false),
            (Some("row-03"), false)
        ]
    );
    assert_eq!(
        page.items
            .iter()
            .map(|item| item.article_key.as_str())
            .collect::<Vec<_>>(),
        ["row-01"]
    );
    assert_eq!(page.next_cursor.as_deref(), Some("row-03"));
}

#[test]
fn article_event_page_with_only_invalid_rows_can_still_advance() {
    let body = serde_json::json!({
        "data": {
            "eventId": "event-browse",
            "canonicalEventId": "canonical-browse",
            "registeredAt": 1780000000000_u64,
            "items": [{
                "articleKey": "row-04",
                "canonicalUrl": "https://example.test/row-04",
                "title": "Registered article 04",
                "sourceIds": ["history-source"],
                "item": {
                    "id": "row-04",
                    "title": "Registered article 04"
                }
            }]
        },
        "meta": {
            "generatedAt": 1780000000000_u64,
            "itemCount": 1,
            "limit": ARCHIVE_EVENT_PAGE_LIMIT,
            "nextCursor": "row-04"
        },
        "errors": []
    });
    let request = ArticleEventRequest {
        event_id: "event-browse".into(),
        after: Some("row-03".into()),
        expected_identity: None,
    };

    let page = decode_article_event_page(response(31, 200, body.to_string()), &request)
        .expect("an empty projected page keeps the validated raw cursor");
    assert_eq!(page.raw_item_count, 1);
    assert_eq!(page.dropped_item_count, 1);
    assert!(page.items.is_empty());
    assert_eq!(page.rows[0].article_key.as_deref(), Some("row-04"));
    assert!(!page.rows[0].visible);
    assert_eq!(page.next_cursor.as_deref(), Some("row-04"));
}

#[test]
fn article_event_page_rejects_cursor_and_identity_changes_before_projection() {
    let valid = serde_json::json!({
        "articleKey": "row-03",
        "canonicalUrl": "https://example.test/row-03",
        "title": "Registered article 03",
        "sourceIds": ["history-source"],
        "item": {
            "id": "row-03",
            "title": "Registered article 03",
            "url": "https://example.test/row-03"
        }
    });
    let request = ArticleEventRequest {
        event_id: "event-browse".into(),
        after: Some("row-02".into()),
        expected_identity: Some(siftivra_contract::ArticleEventIdentity {
            canonical_event_id: "canonical-browse".into(),
            registered_at: 1780000000000,
        }),
    };
    let body = |canonical_event_id: &str, cursor: &str| {
        serde_json::json!({
            "data": {
                "eventId": "event-browse",
                "canonicalEventId": canonical_event_id,
                "registeredAt": 1780000000000_u64,
                "items": [valid]
            },
            "meta": {
                "generatedAt": 1780000000000_u64,
                "itemCount": 1,
                "limit": ARCHIVE_EVENT_PAGE_LIMIT,
                "nextCursor": cursor
            },
            "errors": []
        })
    };

    assert_eq!(
        decode_article_event_page(
            response(32, 200, body("canonical-browse", "row-02").to_string()),
            &request,
        ),
        Err(DecodeError::HistoryContractViolation {
            request_id: RequestId::new(32),
            error: HistoryValidationError::InvalidCursor,
        })
    );
    assert_eq!(
        decode_article_event_page(
            response(33, 200, body("canonical-other", "row-04").to_string()),
            &request,
        ),
        Err(DecodeError::HistoryContractViolation {
            request_id: RequestId::new(33),
            error: HistoryValidationError::IdentityChanged,
        })
    );
}

#[test]
fn history_decoders_reject_missing_errors_array() {
    let search_request = search_request();
    let mut search: serde_json::Value =
        serde_json::from_str(&search_body("ok", "fts", "", 0)).expect("search fixture");
    search
        .as_object_mut()
        .expect("search envelope object")
        .remove("errors");
    assert!(matches!(
        decode_article_search(
            response(9, 200, serde_json::to_vec(&search).expect("search JSON")),
            &search_request,
        ),
        Err(DecodeError::InvalidJson { request_id, .. })
            if request_id == RequestId::new(9)
    ));

    let event_request = ArticleEventRequest {
        event_id: "event".into(),
        after: None,
        expected_identity: None,
    };
    let mut event: serde_json::Value =
        serde_json::from_str(&event_body(None)).expect("event fixture");
    event
        .as_object_mut()
        .expect("event envelope object")
        .remove("errors");
    assert!(matches!(
        decode_article_event(
            response(10, 200, serde_json::to_vec(&event).expect("event JSON")),
            &event_request,
        ),
        Err(DecodeError::InvalidJson { request_id, .. })
            if request_id == RequestId::new(10)
    ));
}

#[test]
fn history_decode_reuses_status_empty_and_json_boundaries() {
    let request = search_request();
    assert_eq!(
        decode_article_search(response(4, 503, b"not-json"), &request),
        Err(DecodeError::UnexpectedStatus {
            request_id: RequestId::new(4),
            status: 503,
        })
    );
    assert_eq!(
        decode_article_search(response(5, 200, []), &request),
        Err(DecodeError::EmptyBody {
            request_id: RequestId::new(5),
        })
    );
    assert!(matches!(
        decode_article_search(response(6, 200, br#"{"#), &request),
        Err(DecodeError::InvalidJson { request_id, .. }) if request_id == RequestId::new(6)
    ));
}

#[test]
fn history_contract_failures_are_reported_at_decode_boundary() {
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };
    let invalid = search_body("ok", "unavailable", "", 0);
    assert_eq!(
        decode_article_search(response(7, 200, invalid), &request),
        Err(DecodeError::HistoryContractViolation {
            request_id: RequestId::new(7),
            error: HistoryValidationError::InvalidSearchMode,
        })
    );

    let stale_request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("d".into()),
        expected_identity: None,
    };
    assert_eq!(
        decode_article_event(response(8, 200, event_body(Some("d"))), &stale_request),
        Err(DecodeError::HistoryContractViolation {
            request_id: RequestId::new(8),
            error: HistoryValidationError::InvalidCursor,
        })
    );
}

#[test]
fn article_search_decoder_rejects_rows_outside_echoed_source_and_since() {
    let source_request = search_request();
    let mut source_body: serde_json::Value =
        serde_json::from_str(&search_body("ok", "fts", &item_json("a"), 1)).expect("search JSON");
    source_body["data"]["items"][0]["sourceIds"] = serde_json::json!(["hackernews"]);
    assert_eq!(
        decode_article_search(
            response(
                10,
                200,
                serde_json::to_vec(&source_body).expect("source JSON")
            ),
            &source_request,
        ),
        Err(DecodeError::HistoryContractViolation {
            request_id: RequestId::new(10),
            error: HistoryValidationError::InvalidSearchItem,
        })
    );

    let since_ms = 1_781_956_800_000_u64;
    let since_request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: Some(serde_json::json!("2026-06-20T12:00:00+00:00")),
        limit: 20,
    };
    let mut since_body: serde_json::Value =
        serde_json::from_str(&search_body("ok", "fts", &item_json("b"), 1)).expect("search JSON");
    since_body["meta"]["since"] = serde_json::json!(since_ms);
    since_body["data"]["items"][0]["publishedAt"] = serde_json::json!(since_ms - 1);
    assert_eq!(
        decode_article_search(
            response(
                11,
                200,
                serde_json::to_vec(&since_body).expect("since JSON")
            ),
            &since_request,
        ),
        Err(DecodeError::HistoryContractViolation {
            request_id: RequestId::new(11),
            error: HistoryValidationError::InvalidSearchItem,
        })
    );
}
