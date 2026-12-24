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
fn search_rows_must_match_the_requested_source() {
    let mut row = item("outside-requested-source");
    row.source_ids = vec!["hackernews".into(), "rss".into()];
    let mut response = search(ArticleSearchStatus::Ok, ArticleSearchMode::Fts, vec![row]);
    response.meta.item_count = 1;

    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };

    assert_eq!(response.validate(&request), Ok(()));

    response.data.items[0].source_ids = vec!["hackernews".into()];
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );
}

#[test]
fn search_rows_must_match_since_using_published_at() {
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("since-boundary")],
    );
    response.meta.item_count = 1;
    response.meta.since = Some(serde_json::json!(1_781_956_800_000_u64));
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: Some(serde_json::json!("2026-06-20T12:00:00+00:00")),
        limit: 20,
    };

    response.data.items[0].published_at = Some(serde_json::json!(1_781_956_800_000_u64));
    assert_eq!(response.validate(&request), Ok(()));

    response.data.items[0].published_at = Some(serde_json::json!(1_781_956_799_999_u64));
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );

    response.data.items[0].published_at = None;
    response.data.items[0].item.pub_date = Some(serde_json::json!(1_781_956_800_000_u64));
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );

    response.data.items[0].published_at = Some(serde_json::json!("2026-06-20T12:00:00+00:00"));
    assert_eq!(response.validate(&request), Ok(()));

    response.data.items[0].published_at = Some(serde_json::json!("2026-06-20T11:59:59+00:00"));
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );

    response.data.items[0].published_at = Some(serde_json::json!("unknown date"));
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );

    response.data.items[0].published_at = Some(serde_json::json!(1_781_956_800_u64));
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem),
        "numeric JSON publication dates are already UTC milliseconds"
    );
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
fn article_titles_use_utf16_units_for_the_500_limit() {
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: None,
        limit: 20,
    };
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("a")],
    );
    response.meta.item_count = 1;

    response.data.items[0].title = "😀".repeat(250);
    response.data.items[0].item.title = "😀".repeat(250);
    assert_eq!(response.validate(&request), Ok(()));

    response.data.items[0].title = "😀".repeat(251);
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );

    response.data.items[0].title = "😀".repeat(250);
    response.data.items[0].item.title = "😀".repeat(251);
    assert_eq!(
        response.validate(&request),
        Err(HistoryValidationError::InvalidSearchItem)
    );
}

#[test]
fn history_ids_dates_and_urls_use_utf16_units_for_length_limits() {
    assert!(valid_id(&"😀".repeat(80)));
    assert!(!valid_id(&"😀".repeat(81)));
    assert!(valid_source_id(&format!("a{}", "😀".repeat(79))));
    assert!(!valid_source_id(&format!("a{}", "😀".repeat(80))));
    assert!(valid_wire_date(&serde_json::json!("😀".repeat(64))));
    assert!(!valid_wire_date(&serde_json::json!("😀".repeat(65))));

    let prefix = "https://example.test/";
    let valid_units = prefix.encode_utf16().count();
    let valid_url = format!("{prefix}{}", "😀".repeat((4096 - valid_units) / 2));
    assert!(valid_http_url(&valid_url));
    assert!(!valid_http_url(&format!("{valid_url}😀")));
}

#[test]
fn search_echo_validates_normalized_since_value() {
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("a")],
    );
    response.meta.item_count = 1;
    response.meta.since = Some(serde_json::json!(1_781_956_800_000_u64));
    response.data.items[0].published_at = Some(serde_json::json!(1_781_956_800_000_u64));
    response.data.items[0].item.pub_date = Some(serde_json::json!(1_781_956_800_000_u64));
    let request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("rss".into()),
        since: Some(serde_json::json!("2026-06-20T12:00:00+00:00")),
        limit: 20,
    };
    assert_eq!(response.validate(&request), Ok(()));
}

#[test]
fn search_source_echo_matches_service_query_limit() {
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("a")],
    );
    response.meta.item_count = 1;

    let valid_source = "a".repeat(MAX_ARTICLE_SEARCH_SOURCE_ID_LENGTH);
    response.meta.source_id = Some(valid_source.clone());
    response.data.items[0].source_ids = vec![valid_source.clone()];
    let valid_request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some(valid_source),
        since: None,
        limit: 20,
    };
    assert_eq!(response.validate(&valid_request), Ok(()));

    let invalid_source = "b".repeat(MAX_ARTICLE_SEARCH_SOURCE_ID_LENGTH + 1);
    response.meta.source_id = Some(invalid_source.clone());
    let invalid_request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some(invalid_source),
        since: None,
        limit: 20,
    };
    assert_eq!(
        response.validate(&invalid_request),
        Err(HistoryValidationError::InvalidSearchEcho)
    );

    let astral_source = format!("a{}", "😀".repeat(64));
    response.meta.source_id = Some(astral_source.clone());
    let astral_request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some(astral_source),
        since: None,
        limit: 20,
    };
    assert_eq!(
        response.validate(&astral_request),
        Err(HistoryValidationError::InvalidSearchEcho)
    );
}

#[test]
fn search_source_echo_trims_service_query_value_before_validation() {
    let mut response = search(
        ArticleSearchStatus::Ok,
        ArticleSearchMode::Fts,
        vec![item("a")],
    );
    response.meta.item_count = 1;
    response.meta.source_id = Some("rss".into());

    let trimmed_request = ArticleSearchRequest {
        query: "rust".into(),
        source_id: Some("  rss  ".into()),
        since: None,
        limit: 20,
    };
    assert_eq!(response.validate(&trimmed_request), Ok(()));

    for source in ["   ", "r ss", ".rss"] {
        response.meta.source_id = Some(source.trim().into());
        let invalid_request = ArticleSearchRequest {
            source_id: Some(source.into()),
            ..trimmed_request.clone()
        };
        assert_eq!(
            response.validate(&invalid_request),
            Err(HistoryValidationError::InvalidSearchEcho),
            "invalid source query {source:?} must be rejected"
        );
    }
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
