use super::*;

#[test]
fn remote_loader_posts_batch_and_maps_feed_items() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("batch fixture lock");
    let (base_url, worker) = start_batch_fixture("hackernews");

    let items = load_remote_items(&base_url).expect("local remote fixture should load");
    let request = String::from_utf8(worker.join().expect("batch fixture worker"))
        .expect("batch request is valid UTF-8");

    assert!(
        request.starts_with("POST /api/v1/sources/batch HTTP/1.1"),
        "unexpected request: {request}"
    );
    assert!(
        request.contains("hackernews"),
        "unexpected request body: {request}"
    );
    assert!(
        request.contains("limit"),
        "unexpected request body: {request}"
    );
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, "fixture-rust-offline");
    assert_eq!(items[0].title, "How Rust makes offline apps reliable");
    assert!(items[0].source_ids.contains("hackernews"));
}

#[test]
fn undated_source_items_use_updated_time_and_sort_stably() {
    let make_source = |items: serde_json::Value| {
        serde_json::from_value::<SourceResponse>(serde_json::json!({
            "id": "hackernews",
            "status": "success",
            "updatedTime": "2026-12-20T03:00:00Z",
            "items": items,
        }))
        .expect("undated source fixture should decode")
    };
    let make_snapshot = |source: SourceResponse| {
        let mut reducer = Reducer::default();
        let items = source_items_to_feed(source);
        assert_eq!(
            reducer.apply(Scope::new("undated-source"), SourceResult::complete(items)),
            ApplyOutcome::Applied
        );
        reducer
            .snapshot(Scope::new("undated-source"))
            .expect("undated source snapshot")
            .items()
            .to_vec()
    };
    let undated = serde_json::json!({
        "id": "undated",
        "title": "Undated article",
        "url": "https://example.test/articles/undated"
    });
    let dated = serde_json::json!({
        "id": "dated",
        "title": "Dated article",
        "url": "https://example.test/articles/dated",
        "pubDate": "2026-12-20T02:45:00Z"
    });
    let first = make_snapshot(make_source(serde_json::json!([
        dated.clone(),
        undated.clone()
    ])));
    let second = make_snapshot(make_source(serde_json::json!([undated, dated])));

    assert_eq!(first, second);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].id, "undated");
    assert_eq!(first[0].published_at, "2026-12-20T03:00:00Z");
}

#[test]
fn source_item_extra_date_precedes_updated_time_fallback() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "hackernews",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "extra-date",
            "title": "Extra date article",
            "url": "https://example.test/articles/extra-date",
            "extra": {"date": "2026-12-20T02:50:00Z"}
        }]
    }))
    .expect("extra date source fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].published_at, "2026-12-20T02:50:00Z");
}

#[test]
fn invalid_extra_date_uses_updated_time_fallback() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "hackernews",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "invalid-extra-date",
            "title": "Invalid extra date article",
            "url": "https://example.test/articles/invalid-extra-date",
            "extra": {"date": {"not": "a date"}}
        }]
    }))
    .expect("invalid extra date fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].published_at, "2026-12-20T03:00:00Z");
}

#[test]
fn numeric_pub_dates_are_formatted_as_utc_rfc3339() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "hackernews",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "seconds",
            "title": "Seconds timestamp",
            "url": "https://example.test/articles/seconds",
            "pubDate": 1797734700
        }, {
            "id": "milliseconds",
            "title": "Milliseconds timestamp",
            "url": "https://example.test/articles/milliseconds",
            "pubDate": 1797734700123_u64
        }, {
            "id": "numeric-string",
            "title": "Numeric string timestamp",
            "url": "https://example.test/articles/numeric-string",
            "pubDate": "1797733800"
        }]
    }))
    .expect("numeric date source fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items[0].published_at, "2026-12-20T02:45:00Z");
    assert_eq!(items[1].published_at, "2026-12-20T02:45:00.123Z");
    assert_eq!(items[2].published_at, "2026-12-20T02:30:00Z");
}

#[test]
fn zoned_dates_are_utc_and_invalid_numbers_use_updated_time() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "mixed-source",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "string-date",
            "title": "String date",
            "url": "https://example.test/articles/string-date",
            "pubDate": "2026-12-20T02:45:00+01:00"
        }, {
            "id": "invalid-number",
            "title": "Invalid number",
            "url": "https://example.test/articles/invalid-number",
            "pubDate": -1
        }]
    }))
    .expect("mixed date source fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items[0].published_at, "2026-12-20T01:45:00Z");
    assert_eq!(items[1].published_at, "2026-12-20T03:00:00Z");
}

#[test]
fn source_dates_normalize_without_losing_subseconds_or_fallback_order() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "mixed-source",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [
            {"id": "utc", "title": "UTC", "url": "https://example.test/utc",
             "pubDate": "2026-12-20T00:15:30.123456789Z"},
            {"id": "east", "title": "East", "url": "https://example.test/east",
             "pubDate": "2026-12-20T08:15:30.123456789+08:00"},
            {"id": "west", "title": "West", "url": "https://example.test/west",
             "pubDate": "2026-12-19T19:15:30.123456789-05:00"},
            {"id": "rss", "title": "RSS", "url": "https://example.test/rss",
             "pubDate": "Sun, 20 Dec 2026 02:45:00 +0100"},
            {"id": "extra", "title": "Extra", "url": "https://example.test/extra",
             "pubDate": "invalid", "extra": {"date": "2026-12-20T02:00:00+02:00"}},
            {"id": "missing", "title": "Missing", "url": "https://example.test/missing"}
        ]
    }))
    .expect("source date fixture should decode");
    let items = source_items_to_feed(source);
    for item in &items[..3] {
        assert_eq!(item.published_at, "2026-12-20T00:15:30.123456789Z");
    }
    assert_eq!(items[3].published_at, "2026-12-20T01:45:00Z");
    assert_eq!(items[4].published_at, "2026-12-20T00:00:00Z");
    assert_eq!(items[5].published_at, "2026-12-20T03:00:00Z");
    assert_eq!(items[4].url, "https://example.test/extra");
    assert_eq!(items[4].id, "extra");
}

#[test]
fn equivalent_source_dates_have_identical_utc_representations() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "mixed-source", "status": "success", "updatedTime": "2024-01-01T00:00:00Z",
        "items": [
            {"id": "offset", "title": "Offset", "url": "https://example.test/offset",
             "pubDate": "2024-01-01T08:00:00.120+08:00"},
            {"id": "utc", "title": "UTC", "url": "https://example.test/utc",
             "pubDate": "2024-01-01T00:00:00.12Z"},
            {"id": "seconds", "title": "Seconds", "url": "https://example.test/seconds",
             "pubDate": 1704067200.12},
            {"id": "millis", "title": "Millis", "url": "https://example.test/millis",
             "pubDate": 1704067200120_u64}
        ]
    }))
    .expect("equivalent date source fixture should decode");
    let items = source_items_to_feed(source);
    assert_eq!(items.len(), 4);
    assert!(
        items
            .iter()
            .all(|item| item.published_at == "2024-01-01T00:00:00.12Z")
    );
}

#[test]
fn remote_loader_rejects_invalid_base_url_before_network_io() {
    let error = load_remote_items("file:///tmp/news").expect_err("file URL must be rejected");

    assert!(
        error.contains("source base URL"),
        "unexpected error: {error}"
    );
}

#[test]
fn remote_source_discovery_gets_validated_enabled_sources() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("sources fixture lock");
    let (base_url, worker) = start_sources_fixture();

    let sources = load_remote_sources(&base_url).expect("local sources fixture should decode");
    let request = String::from_utf8(worker.join().expect("sources fixture worker"))
        .expect("sources request is valid UTF-8");

    assert!(
        request.starts_with("GET /api/v1/sources HTTP/1.1"),
        "unexpected request: {request}"
    );
    assert_eq!(
        sources,
        vec![SourceOption {
            id: "hackernews".into(),
            name: "Hacker News".into(),
        }]
    );
}

#[test]
fn remote_base_url_validation_requires_explicit_http_url() {
    assert_eq!(
        validate_remote_base_url("https://news.example.test/"),
        Ok("https://news.example.test".to_owned())
    );
    for invalid in [
        "",
        " https://news.example.test",
        "file:///tmp/news",
        "https://news.example.test?token=secret",
        "https://news.example.test#fragment",
    ] {
        assert!(
            validate_remote_base_url(invalid).is_err(),
            "unexpectedly accepted {invalid:?}"
        );
    }
}
