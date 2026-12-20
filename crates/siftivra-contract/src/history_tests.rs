use super::*;

fn item(key: &str) -> ArticleSearchItem {
    ArticleSearchItem {
        article_key: key.into(),
        canonical_url: "https://example.test/article".into(),
        title: "An article".into(),
        published_at: Some(serde_json::json!(1_780_000_000_000_u64)),
        event_id: Some("event".into()),
        source_ids: vec!["rss".into()],
        item: NewsItem {
            id: serde_json::json!("article"),
            title: "An article".into(),
            url: "https://example.test/article".into(),
            mobile_url: None,
            pub_date: Some(serde_json::json!(1_780_000_000_000_u64)),
            extra: None,
        },
        score: None,
    }
}

fn search(
    status: ArticleSearchStatus,
    mode: ArticleSearchMode,
    items: Vec<ArticleSearchItem>,
) -> ArticleSearchResponse {
    ArticleSearchResponse {
        data: ArticleSearchData {
            status,
            search_mode: mode,
            query: "rust".into(),
            items,
        },
        meta: ArticleSearchMeta {
            generated_at: 1_780_000_000_000.0,
            item_count: 0,
            source_id: Some("rss".into()),
            since: None,
            limit: 20,
        },
        errors: Vec::new(),
    }
}

#[test]
fn search_validates_echoes_and_unavailable_mode() {
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("a")],
    );
    response.meta.item_count = 1;
    let request = ArticleSearchRequest {
        query: " rust ".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };
    assert_eq!(response.validate(&request), Ok(()));

    let unavailable = search(
        ArticleSearchStatus::Unavailable,
        ArticleSearchMode::Unavailable,
        Vec::new(),
    );
    assert_eq!(unavailable.validate(&request), Ok(()));
}

#[test]
fn search_rejects_utf16_overlong_query_and_invalid_mode() {
    let response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Unavailable,
        Vec::new(),
    );
    let request = ArticleSearchRequest {
        query: "😀".repeat(129),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchEcho)
    );
    assert!(!valid_query(&"😀".repeat(129)));
}

#[test]
fn history_wire_vectors_reject_bad_source_starts_and_url_authorities() {
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("a")],
    );
    response.meta.item_count = 1;
    let valid_request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };

    let mut invalid_request = valid_request.clone();
    invalid_request.source_id = Some(".rss".into());
    assert_eq!(
        response.validate(&invalid_request),
        Err(HistoryValidationError::InvalidSearchEcho)
    );

    response.data.items[0].source_ids = vec![".rss".into()];
    assert_eq!(
        response.validate(&valid_request),
        Err(HistoryValidationError::InvalidSearchItem)
    );

    for url in [
        "https:///missing-host",
        "https://user@example.test/article",
        "https://example.test:bad/article",
    ] {
        let mut invalid = item("url");
        invalid.canonical_url = url.into();
        invalid.item.url = url.into();
        response.data.items = vec![invalid];
        assert_eq!(
            response.validate(&valid_request),
            Err(HistoryValidationError::InvalidSearchItem),
            "URL vector {url:?} must be rejected"
        );
    }

    let mut loopback = item("loopback");
    loopback.canonical_url = "https://127.0.0.1:4444/article".into();
    loopback.item.url = loopback.canonical_url.clone();
    response.data.items = vec![loopback];
    assert_eq!(response.validate(&valid_request), Ok(()));
}

#[test]
fn history_wire_vectors_record_time_and_error_compatibility_difference() {
    // The fixed TS baseline applies articleMilliseconds and an empty errors
    // tuple to archive envelopes. Rust keeps the older permissive boundary
    // until an approved contract change chooses to tighten it.
    let mut search_response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("compat")],
    );
    search_response.meta.item_count = 1;
    search_response.meta.generated_at = 0.0;
    search_response.errors.push(ApiError {
        code: None,
        source_id: None,
        message: "diagnostic".into(),
    });
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };
    assert_eq!(search_response.validate(&request), Ok(()));

    let event_response = ArticleEventResponse {
        data: ArticleEventData {
            event_id: "event".into(),
            canonical_event_id: None,
            registered_at: 8_640_000_000_000_001,
            items: Vec::new(),
        },
        meta: ArticleEventMeta {
            generated_at: 0.0,
            item_count: 0,
            limit: ARCHIVE_EVENT_PAGE_LIMIT,
            next_cursor: None,
        },
        errors: vec![ApiError {
            code: None,
            source_id: None,
            message: "diagnostic".into(),
        }],
    };
    let event_request = ArticleEventRequest {
        event_id: "event".into(),
        after: None,
        expected_identity: None,
    };
    assert_eq!(event_response.validate(&event_request), Ok(()));
}

#[test]
fn event_validates_identity_limit_and_cursor_progress() {
    let response = ArticleEventResponse {
        data: ArticleEventData {
            event_id: "event".into(),
            canonical_event_id: None,
            registered_at: 1_780_000_000_000,
            items: vec![item("b")],
        },
        meta: ArticleEventMeta {
            generated_at: 1_780_000_000_000.0,
            item_count: 1,
            limit: ARCHIVE_EVENT_PAGE_LIMIT,
            next_cursor: Some("d".into()),
        },
        errors: Vec::new(),
    };
    let request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("a".into()),
        expected_identity: None,
    };
    assert_eq!(response.validate(&request), Ok(()));
    assert_eq!(response.identity().unwrap().canonical_event_id, "event");
}

#[test]
fn event_accepts_empty_page_with_an_advancing_cursor() {
    let response = ArticleEventResponse {
        data: ArticleEventData {
            event_id: "event".into(),
            canonical_event_id: None,
            registered_at: 1_780_000_000_000,
            items: Vec::new(),
        },
        meta: ArticleEventMeta {
            generated_at: 1_780_000_000_000.0,
            item_count: 0,
            limit: ARCHIVE_EVENT_PAGE_LIMIT,
            next_cursor: Some("d".into()),
        },
        errors: Vec::new(),
    };
    let request = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("b".into()),
        expected_identity: None,
    };

    assert_eq!(response.validate(&request), Ok(()));
}

#[test]
fn event_rejects_candidate_identity_stale_cursor_and_changed_identity() {
    let mut response = ArticleEventResponse {
        data: ArticleEventData {
            event_id: "candidate-event".into(),
            canonical_event_id: None,
            registered_at: 1,
            items: Vec::new(),
        },
        meta: ArticleEventMeta {
            generated_at: 1.0,
            item_count: 0,
            limit: ARCHIVE_EVENT_PAGE_LIMIT,
            next_cursor: None,
        },
        errors: Vec::new(),
    };
    let request = ArticleEventRequest {
        event_id: "candidate-event".into(),
        after: None,
        expected_identity: None,
    };
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidEventIdentity)
    );

    response.data.event_id = "event".into();
    response.data.items = vec![item("z")];
    response.meta.item_count = 1;
    response.meta.next_cursor = Some("b".into());
    let stale = ArticleEventRequest {
        event_id: "event".into(),
        after: Some("b".into()),
        expected_identity: None,
    };
    assert_eq!(
        response.validate(&stale),
        Err(HistoryValidationError::InvalidCursor)
    );

    let mut valid = response;
    valid.meta.next_cursor = None;
    let changed = ArticleEventRequest {
        event_id: "event".into(),
        after: None,
        expected_identity: Some(ArticleEventIdentity {
            canonical_event_id: "other".into(),
            registered_at: 1,
        }),
    };
    assert_eq!(
        valid.validate(&changed),
        Err(HistoryValidationError::IdentityChanged)
    );
}
