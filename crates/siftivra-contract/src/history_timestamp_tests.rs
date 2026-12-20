use super::*;

fn item() -> ArticleSearchItem {
    ArticleSearchItem {
        article_key: "article".into(),
        canonical_url: "https://example.test/article".into(),
        title: "Article".into(),
        published_at: None,
        event_id: None,
        source_ids: vec!["rss".into()],
        item: NewsItem {
            id: serde_json::json!("article"),
            title: "Article".into(),
            url: "https://example.test/article".into(),
            mobile_url: None,
            pub_date: None,
            extra: None,
        },
        score: None,
    }
}

fn search_response(generated_at: f64, errors: Vec<ApiError>) -> ArticleSearchResponse {
    ArticleSearchResponse {
        data: ArticleSearchData {
            status: ArticleSearchStatus::Ok,
            search_mode: ArticleSearchMode::Fts,
            query: "rust".into(),
            items: vec![item()],
        },
        meta: ArticleSearchMeta {
            generated_at,
            item_count: 1,
            source_id: Some("rss".into()),
            since: None,
            limit: 20,
        },
        errors,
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

fn event_response(
    generated_at: f64,
    registered_at: u64,
    errors: Vec<ApiError>,
) -> ArticleEventResponse {
    ArticleEventResponse {
        data: ArticleEventData {
            event_id: "event".into(),
            canonical_event_id: None,
            registered_at,
            items: Vec::new(),
        },
        meta: ArticleEventMeta {
            generated_at,
            item_count: 0,
            limit: ARCHIVE_EVENT_PAGE_LIMIT,
            next_cursor: None,
        },
        errors,
    }
}

fn event_request() -> ArticleEventRequest {
    ArticleEventRequest {
        event_id: "event".into(),
        after: None,
        expected_identity: None,
    }
}

fn diagnostic_error() -> ApiError {
    ApiError {
        code: None,
        source_id: None,
        message: "diagnostic".into(),
    }
}

#[test]
fn search_requires_positive_safe_integer_millisecond_generated_at() {
    let request = search_request();
    for generated_at in [
        0.0,
        -1.0,
        1.5,
        (MAX_ARTICLE_MILLISECONDS + 1) as f64,
        f64::NAN,
        f64::INFINITY,
    ] {
        assert_eq!(
            search_response(generated_at, Vec::new()).validate(&request),
            Err(HistoryValidationError::InvalidSearchMeta),
            "generatedAt vector {generated_at:?} must be rejected"
        );
    }
    assert_eq!(
        search_response(MAX_ARTICLE_MILLISECONDS as f64, Vec::new()).validate(&request),
        Ok(())
    );
}

#[test]
fn event_requires_bounded_integer_millisecond_identity_and_generated_at() {
    let request = event_request();
    for registered_at in [0, MAX_ARTICLE_MILLISECONDS + 1] {
        assert_eq!(
            event_response(1_780_000_000_000.0, registered_at, Vec::new()).validate(&request),
            Err(HistoryValidationError::InvalidEventIdentity),
            "registeredAt vector {registered_at} must be rejected"
        );
    }
    for generated_at in [
        0.0,
        -1.0,
        1.5,
        (MAX_ARTICLE_MILLISECONDS + 1) as f64,
        f64::NAN,
    ] {
        assert_eq!(
            event_response(generated_at, 1_780_000_000_000, Vec::new()).validate(&request),
            Err(HistoryValidationError::InvalidEventMeta),
            "generatedAt vector {generated_at:?} must be rejected"
        );
    }
    assert_eq!(
        event_response(
            MAX_ARTICLE_MILLISECONDS as f64,
            MAX_ARTICLE_MILLISECONDS,
            Vec::new(),
        )
        .validate(&request),
        Ok(())
    );
}

#[test]
fn archive_envelopes_reject_nonempty_errors() {
    let request = search_request();
    assert_eq!(
        search_response(1_780_000_000_000.0, vec![diagnostic_error()]).validate(&request),
        Err(HistoryValidationError::InvalidHistoryErrors)
    );
    assert_eq!(
        event_response(
            1_780_000_000_000.0,
            1_780_000_000_000,
            vec![diagnostic_error()],
        )
        .validate(&event_request()),
        Err(HistoryValidationError::InvalidHistoryErrors)
    );
}

#[test]
fn serde_rejects_non_json_nan_and_infinity_values() {
    for literal in ["NaN", "Infinity", "-Infinity"] {
        let json = format!(
            r#"{{"generatedAt":{literal},"itemCount":0,"sourceId":null,"since":null,"limit":20}}"#
        );
        assert!(
            serde_json::from_str::<ArticleSearchMeta>(&json).is_err(),
            "JSON special float {literal} must not deserialize"
        );
    }
}
