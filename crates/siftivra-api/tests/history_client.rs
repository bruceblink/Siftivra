use std::collections::BTreeMap;

use siftivra_api::{
    DecodeError, FixtureResponse, FixtureTransport, HistoryClient, HistoryClientError, HttpMethod,
    HttpRequest, HttpResponse, HttpTransport, RequestId, TransportError,
};
use siftivra_contract::{ArticleEventRequest, ArticleSearchRequest};

struct RecordingTransport {
    response: HttpResponse,
    requests: Vec<HttpRequest>,
}

impl RecordingTransport {
    fn new(response: HttpResponse) -> Self {
        Self {
            response,
            requests: Vec::new(),
        }
    }
}

impl HttpTransport for RecordingTransport {
    fn send(&mut self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.requests.push(request);
        Ok(self.response.clone())
    }
}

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
        query: "rust".into(),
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

fn event_request() -> ArticleEventRequest {
    ArticleEventRequest {
        event_id: "event".into(),
        after: None,
        expected_identity: None,
    }
}

fn event_body() -> &'static [u8] {
    br#"{
        "data": {"eventId":"event","registeredAt":1780000000000,"items":[]},
        "meta": {"generatedAt":1780000000000,"itemCount":0,"limit":30,"nextCursor":null},
        "errors": []
    }"#
}

#[test]
fn client_search_sends_get_without_body_and_preserves_request_id() {
    let transport = RecordingTransport::new(response(7, 200, search_body()));
    let mut client = HistoryClient::new("https://news.example.test/", transport).unwrap();
    let result = client.search(RequestId::new(7), &search_request()).unwrap();
    assert!(result.data.items.is_empty());

    let transport = client.transport_mut();
    assert_eq!(transport.requests.len(), 1);
    assert_eq!(transport.requests[0].request_id, RequestId::new(7));
    assert_eq!(transport.requests[0].method, HttpMethod::Get);
    assert!(transport.requests[0].body.is_empty());
    assert_eq!(
        transport.requests[0].url,
        "https://news.example.test/api/v1/articles/search?q=rust&limit=20&source=rss"
    );
}

#[test]
fn client_event_builds_fixed_limit_get() {
    let transport = RecordingTransport::new(response(8, 200, event_body()));
    let mut client = HistoryClient::new("https://news.example.test", transport).unwrap();
    client.event(RequestId::new(8), &event_request()).unwrap();

    let request = &client.transport_mut().requests[0];
    assert_eq!(request.method, HttpMethod::Get);
    assert_eq!(request.request_id, RequestId::new(8));
    assert_eq!(
        request.url,
        "https://news.example.test/api/v1/events/event?limit=30"
    );
    assert!(request.body.is_empty());
}

#[test]
fn client_event_page_keeps_valid_rows_and_the_raw_next_cursor() {
    let body = serde_json::json!({
        "data": {
            "eventId": "event",
            "canonicalEventId": "canonical-event",
            "registeredAt": 1780000000000_u64,
            "items": [
                {
                    "articleKey": "row-02",
                    "canonicalUrl": "https://example.test/row-02",
                    "title": "Valid row",
                    "sourceIds": ["rss"],
                    "item": {
                        "id": "row-02",
                        "title": "Valid row",
                        "url": "https://example.test/row-02"
                    }
                },
                {
                    "articleKey": "row-03",
                    "canonicalUrl": "not a URL",
                    "title": "Malformed sibling",
                    "sourceIds": ["rss"],
                    "item": {
                        "id": "row-03",
                        "title": "Malformed sibling",
                        "url": "https://example.test/row-03"
                    }
                }
            ]
        },
        "meta": {
            "generatedAt": 1780000000000_u64,
            "itemCount": 2,
            "limit": 30,
            "nextCursor": "row-03"
        },
        "errors": []
    });
    let transport = RecordingTransport::new(response(18, 200, body.to_string()));
    let mut client = HistoryClient::new("https://news.example.test", transport).unwrap();
    let request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("row-01".into()),
        expected_identity: None,
    };

    let page = client
        .event_page(RequestId::new(18), &request)
        .expect("valid event envelope projects its rows");
    assert_eq!(page.raw_item_count, 2);
    assert_eq!(page.dropped_item_count, 1);
    assert_eq!(
        page.items
            .iter()
            .map(|item| item.article_key.as_str())
            .collect::<Vec<_>>(),
        ["row-02"]
    );
    assert_eq!(page.next_cursor.as_deref(), Some("row-03"));

    let request = &client.transport_mut().requests[0];
    assert_eq!(
        request.url,
        "https://news.example.test/api/v1/events/event?limit=30&after=row-01"
    );
}

#[test]
fn client_accepts_fixture_transport_for_valid_empty_search() {
    let base_url = "https://news.example.test";
    let url = format!("{base_url}/api/v1/articles/search?q=rust&limit=20&source=rss");
    let transport = FixtureTransport::with_base_url(base_url).unwrap().route(
        HttpMethod::Get,
        url,
        FixtureResponse::ok(search_body()),
    );
    let mut client = HistoryClient::new(base_url, transport).unwrap();

    let response = client
        .search(RequestId::new(11), &search_request())
        .expect("fixture response is valid");
    assert!(response.data.items.is_empty());
}

#[test]
fn client_keeps_transport_and_decode_errors_structured_without_input_text() {
    let transport = RecordingTransport::new(response(9, 503, b"not-json"));
    let mut client = HistoryClient::new("https://news.example.test", transport).unwrap();
    let error = client
        .search(RequestId::new(9), &search_request())
        .unwrap_err();
    assert!(matches!(
        error,
        HistoryClientError::Decode(DecodeError::UnexpectedStatus {
            request_id,
            status: 503,
        }) if request_id == RequestId::new(9)
    ));
    assert_eq!(error.to_string(), "history service returned HTTP 503");
}

#[test]
fn client_event_page_reports_non_success_without_exposing_request_or_response() {
    let transport = RecordingTransport::new(response(19, 429, b"sensitive response body"));
    let mut client = HistoryClient::new("https://news.example.test", transport).unwrap();
    let request = ArticleEventRequest {
        event_id: "private-event".into(),
        after: Some("private-cursor".into()),
        expected_identity: None,
    };
    let error = client.event_page(RequestId::new(19), &request).unwrap_err();
    assert!(matches!(
        error,
        HistoryClientError::Decode(DecodeError::UnexpectedStatus { request_id, status: 429 })
            if request_id == RequestId::new(19)
    ));
    let message = error.to_string();
    assert_eq!(message, "history service returned HTTP 429");
    assert!(!message.contains("private"));
    assert!(!message.contains("sensitive"));
    assert!(!message.contains("news.example.test"));
    assert_eq!(client.transport_mut().requests.len(), 1);
}

#[test]
fn client_propagates_history_contract_and_old_cursor_errors() {
    let invalid_mode = br#"{
        "data": {"status":"ok","searchMode":"unavailable","query":"rust","items":[]},
        "meta": {"generatedAt":1780000000000,"itemCount":0,"sourceId":"rss","limit":20},
        "errors": []
    }"#;
    let transport = RecordingTransport::new(response(12, 200, invalid_mode));
    let mut client = HistoryClient::new("https://news.example.test", transport).unwrap();
    let error = client
        .search(RequestId::new(12), &search_request())
        .unwrap_err();
    assert!(matches!(
        error,
        HistoryClientError::Decode(DecodeError::HistoryContractViolation {
            error: siftivra_contract::HistoryValidationError::InvalidSearchMode,
            ..
        })
    ));
    assert_eq!(error.to_string(), "history response validation failed");

    let transport = RecordingTransport::new(response(
        13,
        200,
        br#"{
            "data": {"eventId":"event","registeredAt":1780000000000,"items":[]},
            "meta": {"generatedAt":1780000000000,"itemCount":0,"limit":30,"nextCursor":"d"},
            "errors": []
        }"#,
    ));
    let mut client = HistoryClient::new("https://news.example.test", transport).unwrap();
    let request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("d".into()),
        expected_identity: None,
    };
    let error = client.event(RequestId::new(13), &request).unwrap_err();
    assert!(matches!(
        error,
        HistoryClientError::Decode(DecodeError::HistoryContractViolation {
            error: siftivra_contract::HistoryValidationError::InvalidCursor,
            ..
        })
    ));
}

#[test]
fn client_rejects_invalid_base_before_transport() {
    let transport = RecordingTransport::new(response(10, 200, search_body()));
    let error = match HistoryClient::new("file:///tmp/news", transport) {
        Ok(_) => panic!("invalid base URL must be rejected"),
        Err(error) => error,
    };
    assert!(matches!(error, HistoryClientError::Request(_)));
    assert_eq!(
        error.to_string(),
        "history request rejected: history base URL must be an HTTP(S) origin"
    );
}
