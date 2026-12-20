use std::time::Duration;

use siftivra_api::{DecodeError, HistoryClient, HistoryClientError, RequestId, UreqTransport};
use siftivra_contract::{ArticleEventRequest, ArticleSearchRequest};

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
        request
            .starts_with("GET /api/v1/articles/search?q=rust&limit=20&sourceId=rss HTTP/1.1\r\n")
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
            request_id: RequestId { .. },
            status: 503,
        })
    ));
    assert_eq!(error.to_string(), "history response validation failed");
    assert!(!error.to_string().contains("private"));
    assert!(!error.to_string().contains("sensitive"));
    fixture.wait_until_accepted();
    fixture.join();
}
