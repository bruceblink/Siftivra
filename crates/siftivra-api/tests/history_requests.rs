use siftivra_api::{
    HistoryRequestError, HttpMethod, RequestId, build_article_event_request,
    build_article_search_request,
};
use siftivra_contract::{ArticleEventRequest, ArticleSearchRequest};

fn search_request() -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: "  rust async  ".into(),
        source_id: Some("hacker/news".into()),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: 20,
    }
}

#[test]
fn search_builder_constructs_encoded_read_only_get() {
    let built = build_article_search_request(
        RequestId::new(1),
        "https://news.example.test/",
        &search_request(),
    )
    .expect("valid search request");

    assert_eq!(built.request_id, RequestId::new(1));
    assert_eq!(built.method, HttpMethod::Get);
    assert_eq!(
        built.url,
        "https://news.example.test/api/v1/articles/search?q=rust%20async&limit=20&source=hacker%2Fnews&since=1780000000000"
    );
    assert!(built.body.is_empty());
}

#[test]
fn search_builder_emits_each_query_key_once() {
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: Some(serde_json::json!(1_780_000_000_u64)),
        limit: 20,
    };
    let built =
        build_article_search_request(RequestId::new(16), "https://news.example.test", &request)
            .expect("valid search request");
    let query = built.url.split_once('?').expect("query string").1;
    let keys: Vec<_> = query
        .split('&')
        .map(|part| part.split_once('=').expect("query value").0)
        .collect();

    assert_eq!(keys, ["q", "limit", "source", "since"]);
    assert_eq!(query.matches("q=").count(), 1);
    assert_eq!(query.matches("limit=").count(), 1);
    assert_eq!(query.matches("source=").count(), 1);
    assert_eq!(query.matches("since=").count(), 1);
}

#[test]
fn search_builder_encodes_string_since_and_source() {
    let request = ArticleSearchRequest {
        query: "a+b?".into(),
        source_id: Some("rss/news".into()),
        since: Some(serde_json::json!("2026-06-20T12:00:00+00:00")),
        limit: 1,
    };
    let built = build_article_search_request(RequestId::new(2), "http://localhost:8080", &request)
        .expect("valid string since");
    assert_eq!(
        built.url,
        "http://localhost:8080/api/v1/articles/search?q=a%2Bb%3F&limit=1&source=rss%2Fnews&since=1781956800000"
    );
}

#[test]
fn search_builder_normalizes_second_since_to_milliseconds() {
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: None,
        since: Some(serde_json::json!(1_780_000_000_u64)),
        limit: 20,
    };
    let built =
        build_article_search_request(RequestId::new(10), "https://news.example.test", &request)
            .expect("valid seconds since");
    assert!(built.url.ends_with("since=1780000000000"));
}

#[test]
fn history_search_builder_preserves_old_timestamp_units_on_the_wire() {
    for (since, expected_wire) in [
        (
            serde_json::json!("1970-01-01T00:00:00.001Z"),
            "1970-01-01T00%3A00%3A00.001Z",
        ),
        (
            serde_json::json!("1971-01-01"),
            "1971-01-01T00%3A00%3A00.000Z",
        ),
        (
            serde_json::json!("1973-03-03T09:46:39.999Z"),
            "1973-03-03T09%3A46%3A39.999Z",
        ),
        (
            serde_json::json!("1973-03-03T09:46:40.000Z"),
            "100000000000",
        ),
        (
            serde_json::json!("2023-11-14T00:00:00+08:00"),
            "1699891200000",
        ),
    ] {
        let request = ArticleSearchRequest {
            query: "rust".into(),
            source_id: None,
            since: Some(since),
            limit: 20,
        };
        let built =
            build_article_search_request(RequestId::new(20), "https://news.example.test", &request)
                .expect("valid since value");
        assert!(
            built.url.ends_with(&format!("since={expected_wire}")),
            "{}",
            built.url
        );
    }
}

#[test]
fn history_search_rejects_seconds_that_truncate_to_zero_milliseconds() {
    for since in [serde_json::json!(0.0001), serde_json::json!("0.0001")] {
        let request = ArticleSearchRequest {
            query: "rust".into(),
            source_id: None,
            since: Some(since),
            limit: 20,
        };
        assert_eq!(
            build_article_search_request(RequestId::new(21), "https://news.example.test", &request,),
            Err(HistoryRequestError::InvalidSince)
        );
    }
}

#[test]
fn search_builder_matches_service_source_query_limit() {
    let mut request = search_request();
    request.source_id = Some("  rss  ".into());
    let trimmed =
        build_article_search_request(RequestId::new(11), "https://news.example.test", &request)
            .expect("trimmed source id is accepted");
    assert!(trimmed.url.contains("&source=rss&"));

    request.source_id = Some("a".repeat(128));
    assert!(
        build_article_search_request(RequestId::new(12), "https://news.example.test", &request)
            .is_ok()
    );

    request.source_id = Some("a".repeat(129));
    assert_eq!(
        build_article_search_request(RequestId::new(13), "https://news.example.test", &request),
        Err(HistoryRequestError::InvalidSourceId)
    );

    request.source_id = Some(".rss".into());
    assert_eq!(
        build_article_search_request(RequestId::new(14), "https://news.example.test", &request),
        Err(HistoryRequestError::InvalidSourceId)
    );

    request.source_id = Some(format!("a{}", "😀".repeat(64)));
    assert_eq!(
        build_article_search_request(RequestId::new(15), "https://news.example.test", &request),
        Err(HistoryRequestError::InvalidSourceId)
    );
}

#[test]
fn event_builder_uses_fixed_page_limit_and_cursor() {
    let request = ArticleEventRequest {
        event_id: "event-1".into(),
        after: Some("cursor_2".into()),
        expected_identity: None,
    };
    let built =
        build_article_event_request(RequestId::new(3), "https://news.example.test////", &request)
            .expect("valid event request");
    assert_eq!(built.method, HttpMethod::Get);
    assert_eq!(
        built.url,
        "https://news.example.test/api/v1/events/event-1?limit=30&after=cursor_2"
    );
    assert!(built.body.is_empty());
}

#[test]
fn builders_reject_invalid_base_and_reserved_request_id() {
    let request = search_request();
    assert_eq!(
        build_article_search_request(RequestId::new(4), "file:///tmp/news", &request),
        Err(HistoryRequestError::InvalidBaseUrl)
    );
    assert_eq!(
        build_article_search_request(RequestId::new(0), "https://news.example.test", &request),
        Err(HistoryRequestError::InvalidRequestId)
    );
    assert_eq!(
        build_article_search_request(
            RequestId::new(5),
            "https://user:secret@news.example.test",
            &request
        ),
        Err(HistoryRequestError::InvalidBaseUrl)
    );
}

#[test]
fn builders_reject_invalid_history_keys_and_since_values() {
    let mut search = search_request();
    search.query = "\u{0000}".into();
    assert_eq!(
        build_article_search_request(RequestId::new(6), "https://news.example.test", &search),
        Err(HistoryRequestError::InvalidQuery)
    );

    search.query = "rust".into();
    search.since = Some(serde_json::json!({"secret": "body"}));
    assert_eq!(
        build_article_search_request(RequestId::new(7), "https://news.example.test", &search),
        Err(HistoryRequestError::InvalidSince)
    );

    let candidate = ArticleEventRequest {
        event_id: "candidate-event".into(),
        after: None,
        expected_identity: None,
    };
    assert_eq!(
        build_article_event_request(RequestId::new(8), "https://news.example.test", &candidate),
        Err(HistoryRequestError::InvalidEventId)
    );

    let invalid_cursor = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("cursor value".into()),
        expected_identity: None,
    };
    assert_eq!(
        build_article_event_request(
            RequestId::new(9),
            "https://news.example.test",
            &invalid_cursor
        ),
        Err(HistoryRequestError::InvalidCursor)
    );
}
