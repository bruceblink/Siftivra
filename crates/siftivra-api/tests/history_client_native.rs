use std::time::Duration;

use siftivra_api::{DecodeError, HistoryClient, HistoryClientError, RequestId, UreqTransport};
use siftivra_contract::{ArticleEventRequest, ArticleSearchRequest, HistoryValidationError};

mod support;

use support::HttpFixture;

fn search_request(query: &str) -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: query.into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    }
}

fn search_body() -> &'static [u8] {
    br#"{
        "data": {"status":"unavailable","searchMode":"unavailable","query":"rust","items":[]},
        "meta": {"generatedAt":1780000000000,"itemCount":0,"sourceId":"rss","limit":20},
        "errors": []
    }"#
}

fn event_body() -> &'static [u8] {
    br#"{
        "data": {"eventId":"event","registeredAt":1780000000000,"items":[]},
        "meta": {"generatedAt":1780000000000,"itemCount":0,"limit":30,"nextCursor":"cursor-2"},
        "errors": []
    }"#
}

#[test]
fn native_history_client_search_sends_get_and_decodes_response() {
    let fixture = HttpFixture::start(200, search_body(), Duration::ZERO);
    let base_url = fixture.url.strip_suffix("/fixture").expect("fixture path");
    let mut client = HistoryClient::new(base_url, UreqTransport::new()).unwrap();

    let response = client
        .search(RequestId::new(201), &search_request("rust"))
        .expect("local history search response is valid");
    assert!(response.data.items.is_empty());
    fixture.wait_until_accepted();

    let request = String::from_utf8(fixture.join()).expect("request is valid HTTP text");
    assert!(
        request.starts_with("GET /api/v1/articles/search?q=rust&limit=20&source=rss HTTP/1.1\r\n")
    );
}

#[test]
fn native_history_client_event_sends_cursor_and_decodes_page() {
    let fixture = HttpFixture::start(200, event_body(), Duration::ZERO);
    let base_url = fixture.url.strip_suffix("/fixture").expect("fixture path");
    let mut client = HistoryClient::new(base_url, UreqTransport::new()).unwrap();
    let request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("cursor-1".into()),
        expected_identity: None,
    };

    let response = client
        .event(RequestId::new(202), &request)
        .expect("local history event response is valid");
    assert_eq!(response.meta.next_cursor.as_deref(), Some("cursor-2"));
    fixture.wait_until_accepted();

    let request = String::from_utf8(fixture.join()).expect("request is valid HTTP text");
    assert!(request.starts_with("GET /api/v1/events/event?limit=30&after=cursor-1 HTTP/1.1\r\n"));
}

#[test]
fn native_history_client_hides_query_and_response_body_on_non_success() {
    let fixture = HttpFixture::start(503, b"sensitive response body", Duration::ZERO);
    let base_url = fixture.url.strip_suffix("/fixture").expect("fixture path");
    let mut client = HistoryClient::new(base_url, UreqTransport::new()).unwrap();
    let error = client
        .search(RequestId::new(203), &search_request("private query"))
        .expect_err("non-success status must fail at decode boundary");

    assert!(matches!(
        error,
        HistoryClientError::Decode(DecodeError::UnexpectedStatus {
            request_id,
            status: 503,
        }) if request_id == RequestId::new(203)
    ));
    assert_eq!(error.to_string(), "history service returned HTTP 503");
    assert!(!error.to_string().contains("private"));
    assert!(!error.to_string().contains("sensitive"));
    assert!(!error.to_string().contains(base_url));
    fixture.wait_until_accepted();
    fixture.join();
}

#[test]
fn native_history_client_encodes_early_since_and_accepts_millisecond_echo() {
    let since_ms = 31_536_000_000_u64;
    let body = serde_json::json!({
        "data": {
            "status": "unavailable",
            "searchMode": "unavailable",
            "query": "rust",
            "items": []
        },
        "meta": {
            "generatedAt": since_ms,
            "itemCount": 0,
            "since": since_ms,
            "limit": 20
        },
        "errors": []
    });
    let fixture = HttpFixture::start(
        200,
        serde_json::to_vec(&body).expect("search response JSON"),
        Duration::ZERO,
    );
    let base_url = fixture.url.strip_suffix("/fixture").expect("fixture path");
    let mut client = HistoryClient::new(base_url, UreqTransport::new()).unwrap();
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: None,
        since: Some(serde_json::json!("1971-01-01")),
        limit: 20,
    };

    let decoded = client
        .search(RequestId::new(205), &request)
        .expect("canonical millisecond echo is valid");
    assert!(decoded.data.items.is_empty());
    fixture.wait_until_accepted();
    let captured = String::from_utf8(fixture.join()).expect("request is valid HTTP text");
    assert_eq!(
        captured.lines().next().expect("HTTP request line"),
        "GET /api/v1/articles/search?q=rust&limit=20&since=1971-01-01T00%3A00%3A00.000Z HTTP/1.1"
    );
}

#[test]
fn native_history_client_rejects_a_row_outside_source_and_since_filters() {
    let since_ms = 1_781_956_800_000_u64;
    let body = serde_json::json!({
        "data": {
            "status": "ok",
            "searchMode": "fts",
            "query": "rust",
            "items": [{
                "articleKey": "out-of-scope",
                "canonicalUrl": "https://example.test/out-of-scope",
                "title": "Out of scope article",
                "publishedAt": since_ms - 1,
                "sourceIds": ["hackernews"],
                "item": {
                    "id": "out-of-scope",
                    "title": "Out of scope article",
                    "url": "https://example.test/out-of-scope",
                    "pubDate": since_ms
                }
            }]
        },
        "meta": {
            "generatedAt": since_ms,
            "itemCount": 1,
            "sourceId": "rss",
            "since": since_ms,
            "limit": 20
        },
        "errors": []
    });
    let fixture = HttpFixture::start(
        200,
        serde_json::to_vec(&body).expect("search response JSON"),
        Duration::ZERO,
    );
    let base_url = fixture.url.strip_suffix("/fixture").expect("fixture path");
    let mut client = HistoryClient::new(base_url, UreqTransport::new()).unwrap();
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: Some(serde_json::json!("2026-06-20T12:00:00+00:00")),
        limit: 20,
    };

    let error = client
        .search(RequestId::new(204), &request)
        .expect_err("out-of-scope history row must fail at response validation");
    assert_eq!(error.to_string(), "history response validation failed");
    assert!(matches!(
        error,
        HistoryClientError::Decode(DecodeError::HistoryContractViolation {
            request_id,
            error: HistoryValidationError::InvalidSearchItem,
        }) if request_id == RequestId::new(204)
    ));

    fixture.wait_until_accepted();
    let captured = String::from_utf8(fixture.join()).expect("request is valid HTTP text");
    let request_line = captured.lines().next().expect("HTTP request line");
    assert_eq!(
        request_line,
        "GET /api/v1/articles/search?q=rust&limit=20&source=rss&since=1781956800000 HTTP/1.1"
    );
    assert_eq!(request_line.matches("source=").count(), 1);
    assert_eq!(request_line.matches("since=").count(), 1);
}
