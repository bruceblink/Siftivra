use siftivra_api::{
    HttpMethod, RequestId, SourceBatchRequest, SourceItemsRequest, SourceRequestError,
    build_source_batch_request, build_source_items_request,
};

fn source_items_request() -> SourceItemsRequest {
    SourceItemsRequest {
        expected_source_id: "rss/news".into(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: true,
    }
}

#[test]
fn source_items_builder_encodes_path_and_query_deterministically() {
    let request = build_source_items_request(
        RequestId::new(1),
        "https://news.example.test/",
        &source_items_request(),
    )
    .expect("valid source-items request");
    assert_eq!(request.method, HttpMethod::Get);
    assert_eq!(
        request.url,
        "https://news.example.test/api/v1/sources/rss%2Fnews/items?latest=true&limit=20&since=1780000000000"
    );
    assert!(request.body.is_empty());
}

#[test]
fn source_items_builder_preserves_old_since_units_on_the_wire() {
    let request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(serde_json::json!("1971-01-01")),
        limit: None,
        latest: false,
    };
    let built =
        build_source_items_request(RequestId::new(31), "https://news.example.test", &request)
            .expect("valid old since value");
    assert!(built.url.ends_with("since=1971-01-01T00%3A00%3A00.000Z"));
}

#[test]
fn source_batch_builder_preserves_old_since_units_and_modern_numeric_values() {
    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(serde_json::json!("1970-01-01T00:00:00.001Z")),
        limit: None,
        latest: false,
    };
    let built =
        build_source_batch_request(RequestId::new(32), "https://news.example.test", &request)
            .expect("valid old since value");
    let body: serde_json::Value = serde_json::from_slice(&built.body).expect("JSON body");
    assert_eq!(body["since"], serde_json::json!("1970-01-01T00:00:00.001Z"));

    let modern_request = SourceBatchRequest {
        since: Some(serde_json::json!("2023-11-14T00:00:00+08:00")),
        ..request
    };
    let modern = build_source_batch_request(
        RequestId::new(33),
        "https://news.example.test",
        &modern_request,
    )
    .expect("valid modern since value");
    let body: serde_json::Value = serde_json::from_slice(&modern.body).expect("JSON body");
    assert_eq!(body["since"], serde_json::json!(1_699_891_200_000_u64));
}

#[test]
fn source_builders_reject_seconds_that_truncate_to_zero_milliseconds() {
    for since in [serde_json::json!(0.0001), serde_json::json!("0.0001")] {
        let items = SourceItemsRequest {
            expected_source_id: "rss".into(),
            since: Some(since.clone()),
            limit: None,
            latest: false,
        };
        assert_eq!(
            build_source_items_request(RequestId::new(34), "https://news.example.test", &items),
            Err(SourceRequestError::InvalidSince)
        );

        let batch = SourceBatchRequest {
            source_ids: vec!["rss".into()],
            columns: Vec::new(),
            types: Vec::new(),
            since: Some(since),
            limit: None,
            latest: false,
        };
        assert_eq!(
            build_source_batch_request(RequestId::new(35), "https://news.example.test", &batch),
            Err(SourceRequestError::InvalidSince)
        );
    }
}

#[test]
fn source_items_builder_omits_optional_query_values() {
    let request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: None,
        limit: None,
        latest: false,
    };
    let built =
        build_source_items_request(RequestId::new(2), "https://news.example.test", &request)
            .expect("valid source-items request");
    assert_eq!(
        built.url,
        "https://news.example.test/api/v1/sources/rss/items"
    );
}

#[test]
fn source_builders_use_effective_server_limit_without_mutating_request_value() {
    for (index, (requested, effective)) in [(1, 1), (100, 100), (101, 100), (1000, 100)]
        .into_iter()
        .enumerate()
    {
        let request = SourceItemsRequest {
            expected_source_id: "rss".into(),
            since: None,
            limit: Some(requested),
            latest: false,
        };
        let built = build_source_items_request(
            RequestId::new(20 + index as u64),
            "https://news.example.test",
            &request,
        )
        .expect("positive source-items limit");
        assert_eq!(request.limit, Some(requested));
        assert_eq!(request.effective_limit(), Some(effective));
        assert_eq!(
            built.url,
            format!("https://news.example.test/api/v1/sources/rss/items?limit={effective}")
        );

        let batch = SourceBatchRequest {
            source_ids: vec!["rss".into()],
            columns: Vec::new(),
            types: Vec::new(),
            since: None,
            limit: Some(requested),
            latest: false,
        };
        let built = build_source_batch_request(
            RequestId::new(30 + index as u64),
            "https://news.example.test",
            &batch,
        )
        .expect("positive source-batch limit");
        assert_eq!(batch.limit, Some(requested));
        assert_eq!(batch.effective_limit(), Some(effective));
        let body: serde_json::Value = serde_json::from_slice(&built.body).expect("JSON body");
        assert_eq!(body["limit"], serde_json::json!(effective));
    }
}

#[test]
fn source_batch_builder_uses_latestnews_wire_keys_and_json_body() {
    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: vec![" Technology ".into()],
        types: vec!["normal".into()],
        since: Some(serde_json::json!("2026-06-20T12:00:00Z")),
        limit: Some(20),
        latest: true,
    };
    let built =
        build_source_batch_request(RequestId::new(3), "https://news.example.test", &request)
            .expect("valid source batch request");
    assert_eq!(built.method, HttpMethod::Post);
    assert_eq!(built.url, "https://news.example.test/api/v1/sources/batch");
    let body: serde_json::Value = serde_json::from_slice(&built.body).expect("JSON body");
    assert_eq!(body["sources"], serde_json::json!(["rss"]));
    assert_eq!(body["column"], serde_json::json!(["Technology"]));
    assert_eq!(body["type"], serde_json::json!(["normal"]));
    assert_eq!(body["limit"], serde_json::json!(20));
    assert_eq!(body["since"], serde_json::json!(1_781_956_800_000_u64));
    assert_eq!(body["latest"], serde_json::json!(true));
    assert!(body.get("source").is_none());
}

#[test]
fn source_batch_builder_supports_selector_only_requests() {
    let request = SourceBatchRequest {
        source_ids: Vec::new(),
        columns: vec!["Technology".into()],
        types: Vec::new(),
        since: None,
        limit: None,
        latest: false,
    };
    let built =
        build_source_batch_request(RequestId::new(4), "https://news.example.test", &request)
            .expect("selector-only request");
    let body: serde_json::Value = serde_json::from_slice(&built.body).expect("JSON body");
    assert_eq!(body, serde_json::json!({"column": ["Technology"]}));
}

#[test]
fn source_batch_builder_rejects_more_than_one_hundred_explicit_sources() {
    let mut request = SourceBatchRequest {
        source_ids: (0..100).map(|index| format!("source-{index:03}")).collect(),
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    assert!(
        build_source_batch_request(RequestId::new(10), "https://news.example.test", &request)
            .is_ok()
    );
    request.source_ids.push("source-100".into());
    assert_eq!(
        build_source_batch_request(RequestId::new(10), "https://news.example.test", &request),
        Err(SourceRequestError::InvalidSelectorCount)
    );
}

#[test]
fn source_builders_reject_invalid_bounds_and_missing_selector() {
    let mut items = source_items_request();
    items.expected_source_id = "bad id".into();
    assert_eq!(
        build_source_items_request(RequestId::new(5), "https://news.example.test", &items),
        Err(SourceRequestError::InvalidSourceId)
    );
    items.expected_source_id = "rss".into();
    items.limit = Some(0);
    assert_eq!(
        build_source_items_request(RequestId::new(6), "https://news.example.test", &items),
        Err(SourceRequestError::InvalidLimit)
    );

    let mut batch = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(0),
        latest: false,
    };
    assert_eq!(
        build_source_batch_request(RequestId::new(7), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidLimit)
    );
    batch.limit = None;
    batch.source_ids.clear();
    assert_eq!(
        build_source_batch_request(RequestId::new(8), "https://news.example.test", &batch),
        Err(SourceRequestError::MissingSelector)
    );
    batch.columns = vec!["x".repeat(161)];
    assert_eq!(
        build_source_batch_request(RequestId::new(9), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidSelector)
    );
}

#[test]
fn source_builders_match_utf16_selector_bounds_and_keep_safe_source_prefix() {
    let mut items = source_items_request();
    items.expected_source_id = "a".repeat(160);
    assert!(
        build_source_items_request(RequestId::new(11), "https://news.example.test", &items).is_ok()
    );

    items.expected_source_id = "a".repeat(161);
    assert_eq!(
        build_source_items_request(RequestId::new(12), "https://news.example.test", &items),
        Err(SourceRequestError::InvalidSourceId)
    );

    items.expected_source_id = format!("a{}x", "😀".repeat(79));
    assert!(
        build_source_items_request(RequestId::new(13), "https://news.example.test", &items).is_ok()
    );
    items.expected_source_id = format!("a{}", "😀".repeat(80));
    assert_eq!(
        build_source_items_request(RequestId::new(14), "https://news.example.test", &items),
        Err(SourceRequestError::InvalidSourceId)
    );

    items.expected_source_id = ".rss".into();
    assert_eq!(
        build_source_items_request(RequestId::new(15), "https://news.example.test", &items),
        Err(SourceRequestError::InvalidSourceId)
    );

    let mut batch = SourceBatchRequest {
        source_ids: vec!["s".repeat(160)],
        columns: vec!["c".repeat(160)],
        types: vec!["t".repeat(160)],
        since: None,
        limit: None,
        latest: false,
    };
    assert!(
        build_source_batch_request(RequestId::new(16), "https://news.example.test", &batch).is_ok()
    );

    batch.source_ids[0] = "s".repeat(161);
    assert_eq!(
        build_source_batch_request(RequestId::new(17), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidSourceId)
    );
    batch.source_ids[0] = "s".repeat(160);
    batch.columns[0] = "c".repeat(161);
    assert_eq!(
        build_source_batch_request(RequestId::new(18), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidSelector)
    );
    batch.columns[0] = "c".repeat(160);
    batch.types[0] = "t".repeat(161);
    assert_eq!(
        build_source_batch_request(RequestId::new(19), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidSelector)
    );
    batch.types[0] = "t".repeat(160);

    batch.columns[0] = format!("c{}x", "😀".repeat(79));
    assert!(
        build_source_batch_request(RequestId::new(20), "https://news.example.test", &batch).is_ok()
    );
    batch.columns[0] = format!("c{}", "😀".repeat(80));
    assert_eq!(
        build_source_batch_request(RequestId::new(21), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidSelector)
    );
    batch.columns[0] = "c".repeat(160);

    batch.types[0] = format!("t{}x", "😀".repeat(79));
    assert!(
        build_source_batch_request(RequestId::new(22), "https://news.example.test", &batch).is_ok()
    );
    batch.types[0] = format!("t{}", "😀".repeat(80));
    assert_eq!(
        build_source_batch_request(RequestId::new(23), "https://news.example.test", &batch),
        Err(SourceRequestError::InvalidSelector)
    );
}

#[test]
fn source_builders_reject_reserved_ids_invalid_since_and_duplicate_sources() {
    let request = SourceBatchRequest {
        source_ids: vec!["rss".into(), "rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: None,
        latest: false,
    };
    assert_eq!(
        build_source_batch_request(RequestId::new(9), "https://news.example.test", &request),
        Err(SourceRequestError::InvalidSourceId)
    );

    let invalid_since = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(serde_json::json!({"bad": true})),
        limit: None,
        latest: false,
    };
    assert_eq!(
        build_source_items_request(
            RequestId::new(10),
            "https://news.example.test",
            &invalid_since
        ),
        Err(SourceRequestError::InvalidSince)
    );
    assert_eq!(
        build_source_items_request(
            RequestId::new(0),
            "https://news.example.test",
            &source_items_request()
        ),
        Err(SourceRequestError::InvalidRequestId)
    );
}
