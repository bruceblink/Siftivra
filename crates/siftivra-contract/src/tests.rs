use super::*;

fn source(id: &str, home: Option<&str>) -> SourceMetadataItem {
    SourceMetadataItem {
        id: id.into(),
        name: "Example source".into(),
        interval: 60.0,
        color: "primary".into(),
        source_type: "normal".into(),
        disabled: false,
        column: None,
        column_name: None,
        title: None,
        description: None,
        home: home.map(str::to_owned),
        redirect_to: None,
        disable_reason: None,
    }
}

fn sources_response(items: Vec<SourceMetadataItem>) -> SourcesResponse {
    SourcesResponse {
        meta: SourcesMeta {
            generated_at: 1_780_000_000_000.0,
            source_count: items.len(),
            redirect_count: 0,
            disabled_count: 0,
            column_count: 0,
        },
        data: SourcesData {
            sources: items,
            columns: Vec::new(),
        },
        errors: Vec::new(),
    }
}

#[test]
fn node_requires_non_empty_identity_and_version() {
    let response = NodeResponse {
        data: NodeData {
            node: NodeIdentity {
                id: "node-a".into(),
                name: "LatestNews".into(),
                version: "1.0.0".into(),
                homepage: Some("https://news.example.test".into()),
            },
            api_base_path: "/api".into(),
            endpoints: std::collections::BTreeMap::new(),
            connections: serde_json::Value::Null,
            sources: Vec::new(),
            columns: Vec::new(),
        },
        meta: NodeMeta {
            generated_at: 1_780_000_000_000.0,
        },
        errors: Vec::new(),
    };
    assert_eq!(response.validate(), Ok(()));

    let mut invalid = response;
    invalid.data.node.version.clear();
    assert_eq!(
        invalid.validate(),
        Err(ValidationError::InvalidNodeIdentity)
    );
}

#[test]
fn wire_fields_use_latestnews_camel_case_names() {
    let response: SourcesResponse = serde_json::from_str(
        r#"{
                "data": {
                    "sources": [{
                        "id": "rss",
                        "name": "Example source",
                        "interval": 60,
                        "color": "primary",
                        "type": "normal",
                        "disabled": false,
                        "columnName": "Technology",
                        "home": "https://example.test"
                    }],
                    "columns": [{"id": "tech", "name": "Technology", "sourceIds": ["rss"]}]
                },
                "meta": {
                    "generatedAt": 1780000000000,
                    "sourceCount": 1,
                    "redirectCount": 0,
                    "disabledCount": 0,
                    "columnCount": 1
                },
                "errors": []
            }"#,
    )
    .unwrap();
    assert_eq!(
        response.data.sources[0].column_name.as_deref(),
        Some("Technology")
    );
    assert_eq!(response.data.columns[0].source_ids, ["rss"]);
    assert_eq!(response.validate(), Ok(()));
}

#[test]
fn sources_accept_a_valid_empty_catalog() {
    assert_eq!(sources_response(Vec::new()).validate(), Ok(()));
}

#[test]
fn sources_reject_duplicate_ids_and_invalid_home_urls() {
    let duplicate = sources_response(vec![source("rss", None), source("rss", None)]);
    assert_eq!(
        duplicate.validate(),
        Err(ValidationError::DuplicateSourceId)
    );

    let invalid_home = sources_response(vec![source("rss", Some("javascript:alert(1)"))]);
    assert_eq!(
        invalid_home.validate(),
        Err(ValidationError::InvalidSourceHome)
    );
}

#[test]
fn source_ids_and_home_urls_are_bounded() {
    let invalid_id = sources_response(vec![source("bad id", Some("https://example.test"))]);
    assert_eq!(invalid_id.validate(), Err(ValidationError::InvalidSourceId));

    let invalid_home = sources_response(vec![source("rss", Some("https://example.test/a b"))]);
    assert_eq!(
        invalid_home.validate(),
        Err(ValidationError::InvalidSourceHome)
    );
}

#[test]
fn batch_decodes_real_source_response_fixture_and_meta() {
    let response: BatchResponse = serde_json::from_str(
        r#"{
                "data": [{
                    "id": "rss",
                    "status": "success",
                    "updatedTime": 1780000000000,
                    "items": [{
                        "id": 123,
                        "title": "A useful article",
                        "url": "https://example.test/article-1",
                        "pubDate": "2026-12-20T00:00:00Z"
                    }]
                }],
                "meta": {
                    "generatedAt": 1780000000000,
                    "requestedSourceCount": 1,
                    "resolvedSourceCount": 1,
                    "partial": false,
                    "omittedSourceIds": [],
                    "itemCount": 1,
                    "unfilteredItemCount": 1,
                    "filters": {
                        "sourceIds": ["rss"],
                        "columns": [],
                        "types": [],
                        "since": 1780000000000,
                        "limit": 20
                    }
                },
                "errors": []
            }"#,
    )
    .unwrap();

    assert_eq!(response.data[0].id, "rss");
    assert_eq!(response.data[0].status, SourceStatus::Success);
    assert_eq!(response.data[0].items[0].id, serde_json::json!(123));
    assert_eq!(response.meta.filters.source_ids, ["rss"]);
    assert_eq!(response.meta.item_count, 1);
    assert_eq!(response.validate(), Ok(()));
}

fn batch_meta(item_count: usize, resolved_source_count: usize) -> BatchMeta {
    BatchMeta {
        generated_at: 1_780_000_000_000.0,
        requested_source_count: resolved_source_count,
        resolved_source_count,
        partial: false,
        omitted_source_ids: Vec::new(),
        item_count,
        unfiltered_item_count: item_count,
        filters: BatchFilters {
            source_ids: vec!["rss".into()],
            columns: Vec::new(),
            types: Vec::new(),
            since: None,
            limit: Some(100),
        },
    }
}

fn valid_source_response(id: &str) -> SourceResponse {
    SourceResponse {
        id: id.into(),
        status: SourceStatus::Success,
        name: None,
        updated_time: serde_json::json!(1_780_000_000_000_u64),
        items: Vec::new(),
    }
}

#[test]
fn batch_rejects_non_http_news_item_url() {
    let response = BatchResponse {
        data: vec![SourceResponse {
            id: "rss".into(),
            status: SourceStatus::Success,
            name: None,
            updated_time: serde_json::json!(1_780_000_000_000_u64),
            items: vec![NewsItem {
                id: serde_json::json!("article-1"),
                title: "A useful article".into(),
                url: "javascript:alert(1)".into(),
                mobile_url: None,
                pub_date: Some(serde_json::json!("2026-12-20T00:00:00Z")),
                extra: None,
            }],
        }],
        meta: batch_meta(1, 1),
        errors: Vec::new(),
    };

    assert_eq!(response.validate(), Err(ValidationError::InvalidItemUrl));
}

#[test]
fn batch_rejects_non_object_news_item_extra() {
    for extra in [
        serde_json::json!("invalid"),
        serde_json::json!(["invalid"]),
        serde_json::json!(42),
    ] {
        let response: BatchResponse = serde_json::from_value(serde_json::json!({
            "data": [{
                "id": "rss",
                "status": "success",
                "updatedTime": 1_780_000_000_000_u64,
                "items": [{
                    "id": "article-1",
                    "title": "A useful article",
                    "url": "https://example.test/article-1",
                    "extra": extra
                }]
            }],
            "meta": {
                "generatedAt": 1_780_000_000_000_u64,
                "requestedSourceCount": 1,
                "resolvedSourceCount": 1,
                "partial": false,
                "omittedSourceIds": [],
                "itemCount": 1,
                "unfilteredItemCount": 1,
                "filters": {"sourceIds": ["rss"], "columns": [], "types": []}
            },
            "errors": []
        }))
        .expect("non-object extra must deserialize for validation");

        assert_eq!(response.validate(), Err(ValidationError::InvalidItemExtra));
    }

    let mut null_extra = serde_json::json!({
        "data": [{
            "id": "rss",
            "status": "success",
            "updatedTime": 1_780_000_000_000_u64,
            "items": [{
                "id": "article-1",
                "title": "A useful article",
                "url": "https://example.test/article-1",
                "extra": null
            }]
        }],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 1,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 1,
            "unfilteredItemCount": 1,
            "filters": {"sourceIds": ["rss"], "columns": [], "types": []}
        },
        "errors": []
    });
    assert!(serde_json::from_value::<BatchResponse>(null_extra.take()).is_err());
}

fn batch_with_extra(extra: serde_json::Value) -> BatchResponse {
    serde_json::from_value(serde_json::json!({
        "data": [{
            "id": "rss",
            "status": "success",
            "updatedTime": 1_780_000_000_000_u64,
            "items": [{
                "id": "article-1",
                "title": "A useful article",
                "url": "https://example.test/article-1",
                "extra": extra
            }]
        }],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 1,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 1,
            "unfilteredItemCount": 1,
            "filters": {"sourceIds": ["rss"], "columns": [], "types": []}
        },
        "errors": []
    }))
    .expect("extra fixture must deserialize")
}

#[test]
fn batch_validates_known_extra_fields_and_keeps_unknown_fields() {
    let valid = serde_json::json!({
        "hover": "hover text",
        "date": " 2026-12-20T00:00:00Z ",
        "info": false,
        "diff": -1.5,
        "icon": {"url": " icon.svg ", "scale": 10.0},
        "futureField": {"kept": true}
    });
    let response = batch_with_extra(valid);
    assert_eq!(response.validate(), Ok(()));
    assert!(
        response.data[0].items[0]
            .extra
            .as_ref()
            .and_then(|extra| extra.get("futureField"))
            .is_some()
    );

    for extra in [
        serde_json::json!({"hover": 1}),
        serde_json::json!({"hover": "x".repeat(8_193)}),
        serde_json::json!({"date": true}),
        serde_json::json!({"date": "  "}),
        serde_json::json!({"info": true}),
        serde_json::json!({"info": "x".repeat(1_025)}),
        serde_json::json!({"diff": "1.5"}),
        serde_json::json!({"icon": true}),
        serde_json::json!({"icon": "  "}),
        serde_json::json!({"icon": {"url": "icon.svg", "scale": 10.1}}),
        serde_json::json!({"icon": {"url": "icon.svg"}}),
    ] {
        assert_eq!(
            batch_with_extra(extra).validate(),
            Err(ValidationError::InvalidItemExtra)
        );
    }
}

#[test]
fn batch_rejects_more_than_one_hundred_sources() {
    let source = valid_source_response("rss");
    let response = BatchResponse {
        data: vec![source; 101],
        meta: batch_meta(0, 101),
        errors: Vec::new(),
    };

    assert_eq!(
        response.validate(),
        Err(ValidationError::InvalidBatchItemCount)
    );
}

#[test]
fn batch_rejects_duplicate_or_unselected_source_ids() {
    let mut meta = batch_meta(0, 2);
    meta.partial = true;
    let response = BatchResponse {
        data: vec![valid_source_response("rss"), valid_source_response("rss")],
        meta,
        errors: Vec::new(),
    };

    assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));
}

#[test]
fn complete_batch_rejects_omitted_sources_and_errors() {
    let mut meta = batch_meta(0, 2);
    meta.filters.source_ids = vec!["rss".into(), "other".into()];
    meta.omitted_source_ids = vec!["other".into()];
    let response = BatchResponse {
        data: vec![valid_source_response("rss")],
        meta,
        errors: vec![ApiError {
            code: Some("temporary".into()),
            source_id: Some("other".into()),
            message: "source unavailable".into(),
        }],
    };

    assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));
}

#[test]
fn source_and_batch_keep_unknown_error_codes_as_opaque_diagnostics() {
    let unknown_code = "FUTURE_SOURCE_ERROR";
    let source_items = SourceItemsResponse {
        data: valid_source_response("rss"),
        meta: SourceItemsMeta {
            generated_at: 1_780_000_000_000.0,
            source_id: "rss".into(),
            status: SourceStatus::Success,
            item_count: 0,
            unfiltered_item_count: 0,
            since: None,
            limit: Some(20),
        },
        errors: vec![ApiError {
            code: Some(unknown_code.into()),
            source_id: Some("rss".into()),
            message: "future diagnostic".into(),
        }],
    };
    assert_eq!(source_items.validate(), Ok(()));
    assert_eq!(source_items.errors[0].code.as_deref(), Some(unknown_code));

    let mut meta = batch_meta(0, 1);
    meta.partial = true;
    let batch = BatchResponse {
        data: vec![valid_source_response("rss")],
        meta,
        errors: vec![ApiError {
            code: Some(unknown_code.into()),
            source_id: Some("rss".into()),
            message: "future diagnostic".into(),
        }],
    };
    assert_eq!(batch.validate(), Ok(()));
    assert_eq!(batch.errors[0].code.as_deref(), Some(unknown_code));
}

#[test]
fn batch_rejects_oversized_error_payloads() {
    let mut response = BatchResponse {
        data: vec![valid_source_response("rss")],
        meta: batch_meta(0, 1),
        errors: Vec::new(),
    };
    response.errors = vec![
        ApiError {
            code: None,
            source_id: None,
            message: "error".into(),
        };
        513
    ];

    assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));
}

#[test]
fn batch_filter_since_rejects_old_items_and_accepts_empty_results() {
    let mut meta = batch_meta(1, 1);
    meta.unfiltered_item_count = 2;
    meta.filters.since = Some(serde_json::json!(1_780_000_000_000_u64));
    meta.filters.limit = Some(20);
    let old_item = NewsItem {
        id: serde_json::json!("old"),
        title: "Old article".into(),
        url: "https://example.test/old".into(),
        mobile_url: None,
        pub_date: Some(serde_json::json!(1_779_999_999_999_u64)),
        extra: None,
    };
    let response = BatchResponse {
        data: vec![SourceResponse {
            items: vec![old_item],
            ..valid_source_response("rss")
        }],
        meta,
        errors: Vec::new(),
    };
    assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));

    let mut empty_meta = batch_meta(0, 1);
    empty_meta.unfiltered_item_count = 2;
    empty_meta.filters.since = Some(serde_json::json!(1_780_000_000_000_u64));
    empty_meta.filters.limit = Some(20);
    let empty = BatchResponse {
        data: vec![valid_source_response("rss")],
        meta: empty_meta,
        errors: Vec::new(),
    };
    assert_eq!(empty.validate(), Ok(()));

    let mut invalid_empty_limit = empty;
    invalid_empty_limit.meta.filters.limit = Some(0);
    assert_eq!(
        invalid_empty_limit.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );
}

#[test]
fn source_items_filter_uses_extra_date_and_rejects_invalid_since_or_limit() {
    let response = SourceItemsResponse {
        data: SourceResponse {
            id: "rss".into(),
            status: SourceStatus::Success,
            name: None,
            updated_time: serde_json::json!(1_780_000_000_000_u64),
            items: vec![NewsItem {
                id: serde_json::json!("article"),
                title: "Article".into(),
                url: "https://example.test/article".into(),
                mobile_url: None,
                pub_date: None,
                extra: Some(serde_json::json!({"date": 1_780_000_000_000_u64})),
            }],
        },
        meta: SourceItemsMeta {
            generated_at: 1_780_000_000_000.0,
            source_id: "rss".into(),
            status: SourceStatus::Success,
            item_count: 1,
            unfiltered_item_count: 1,
            since: Some(serde_json::json!(1_780_000_000_000_u64)),
            limit: Some(1),
        },
        errors: Vec::new(),
    };
    // The item timestamp equals the response since boundary and is accepted.
    assert_eq!(response.validate(), Ok(()));

    let mut old = response.clone();
    old.data.items[0].extra = Some(serde_json::json!({"date": 1_779_999_999_999_u64}));
    assert_eq!(old.validate(), Err(ValidationError::InvalidBatchMeta));

    let mut missing_timestamp = response.clone();
    missing_timestamp.data.items[0].extra = None;
    assert_eq!(
        missing_timestamp.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut invalid_since = response.clone();
    invalid_since.meta.since = Some(serde_json::json!({"invalid": true}));
    assert_eq!(
        invalid_since.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut noncanonical_since = response.clone();
    noncanonical_since.meta.since = Some(serde_json::json!("2026-06-20T12:00:00Z"));
    assert_eq!(
        noncanonical_since.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut seconds_since = response.clone();
    seconds_since.meta.since = Some(serde_json::json!(1_780_000_000_u64));
    assert_eq!(seconds_since.validate(), Ok(()));

    let mut early_milliseconds = response.clone();
    early_milliseconds.meta.since = Some(serde_json::json!(1_000_000_u64));
    early_milliseconds.data.items[0].extra = Some(serde_json::json!({"date": 1_000_000_u64}));
    assert_eq!(early_milliseconds.validate(), Ok(()));

    let mut max_limit = response.clone();
    max_limit.meta.limit = Some(100);
    assert_eq!(max_limit.validate(), Ok(()));

    let mut over_limit = response.clone();
    over_limit.meta.limit = Some(101);
    assert_eq!(
        over_limit.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut empty_limit = over_limit;
    empty_limit.data.items.clear();
    empty_limit.meta.item_count = 0;
    empty_limit.meta.unfiltered_item_count = 0;
    assert_eq!(
        empty_limit.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );
}

fn envelope_news_item(index: usize) -> NewsItem {
    NewsItem {
        id: serde_json::json!(format!("article-{index}")),
        title: "Article".into(),
        url: format!("https://example.test/article-{index}"),
        mobile_url: None,
        pub_date: Some(serde_json::json!(1_780_000_000_000_u64)),
        extra: None,
    }
}

fn source_items_response_with_count(count: usize) -> SourceItemsResponse {
    let mut data = valid_source_response("rss");
    data.items = (0..count).map(envelope_news_item).collect();
    SourceItemsResponse {
        data,
        meta: SourceItemsMeta {
            generated_at: 1_780_000_000_000.0,
            source_id: "rss".into(),
            status: SourceStatus::Success,
            item_count: count,
            unfiltered_item_count: count,
            since: None,
            limit: Some(100),
        },
        errors: Vec::new(),
    }
}

fn batch_response_with_count(count: usize) -> BatchResponse {
    let mut data = valid_source_response("rss");
    data.items = (0..count).map(envelope_news_item).collect();
    BatchResponse {
        data: vec![data],
        meta: BatchMeta {
            generated_at: 1_780_000_000_000.0,
            requested_source_count: 1,
            resolved_source_count: 1,
            partial: false,
            omitted_source_ids: Vec::new(),
            item_count: count,
            unfiltered_item_count: count,
            filters: BatchFilters {
                source_ids: vec!["rss".into()],
                columns: Vec::new(),
                types: Vec::new(),
                since: None,
                limit: Some(100),
            },
        },
        errors: Vec::new(),
    }
}

#[test]
fn source_items_envelope_bounds_reject_oversized_counts_and_errors() {
    assert_eq!(source_items_response_with_count(30).validate(), Ok(()));
    assert_eq!(
        source_items_response_with_count(31).validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_unfiltered = source_items_response_with_count(0);
    too_many_unfiltered.meta.unfiltered_item_count = 31;
    assert_eq!(
        too_many_unfiltered.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_errors = source_items_response_with_count(0);
    too_many_errors.errors = (0..=512)
        .map(|_| ApiError {
            code: None,
            source_id: None,
            message: "error".into(),
        })
        .collect();
    assert_eq!(
        too_many_errors.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut long_error = source_items_response_with_count(0);
    long_error.errors = vec![ApiError {
        code: None,
        source_id: None,
        message: "😀".repeat(513),
    }];
    assert_eq!(
        long_error.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );
    long_error.errors[0].source_id = Some("x".repeat(161));
    long_error.errors[0].message = "error".into();
    assert_eq!(
        long_error.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );
}

#[test]
fn batch_envelope_bounds_reject_unfiltered_items_selectors_and_source_items() {
    assert_eq!(batch_response_with_count(30).validate(), Ok(()));
    assert_eq!(
        batch_response_with_count(31).data[0].validate(),
        Err(ValidationError::InvalidBatchMeta)
    );
    assert_eq!(
        batch_response_with_count(31).validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_unfiltered = batch_response_with_count(0);
    too_many_unfiltered.meta.unfiltered_item_count = 3_001;
    assert_eq!(
        too_many_unfiltered.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_requested = batch_response_with_count(0);
    too_many_requested.meta.partial = true;
    too_many_requested.meta.requested_source_count = 513;
    assert_eq!(
        too_many_requested.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_columns = batch_response_with_count(0);
    too_many_columns.meta.filters.columns = (0..=100).map(|i| format!("column-{i}")).collect();
    assert_eq!(
        too_many_columns.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_types = batch_response_with_count(0);
    too_many_types.meta.filters.types = (0..=100).map(|i| format!("type-{i}")).collect();
    assert_eq!(
        too_many_types.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_sources = batch_response_with_count(0);
    too_many_sources.meta.filters.source_ids = (0..=100).map(|i| format!("source-{i}")).collect();
    assert_eq!(
        too_many_sources.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut too_many_omitted = batch_response_with_count(0);
    too_many_omitted.meta.omitted_source_ids = (0..=100).map(|i| format!("source-{i}")).collect();
    assert_eq!(
        too_many_omitted.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut invalid_column = batch_response_with_count(0);
    invalid_column.meta.filters.columns = vec!["x".repeat(161)];
    assert_eq!(
        invalid_column.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut invalid_type = batch_response_with_count(0);
    invalid_type.meta.filters.types = vec!["x".repeat(161)];
    assert_eq!(
        invalid_type.validate(),
        Err(ValidationError::InvalidBatchMeta)
    );

    let mut whitespace_type = batch_response_with_count(0);
    whitespace_type.meta.filters.types = vec!["type value".into()];
    assert_eq!(whitespace_type.validate(), Ok(()));
}
