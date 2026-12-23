use super::{ApiError, BatchResponse, SourceBatchRequest, SourceItemsRequest, SourceItemsResponse};

fn source_items_response() -> SourceItemsResponse {
    serde_json::from_value(serde_json::json!({
        "data": {
            "id": "rss",
            "status": "success",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "sourceId": "rss",
            "status": "success",
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "since": 1_780_000_000_000_u64,
            "limit": 20
        },
        "errors": []
    }))
    .unwrap()
}

fn batch_response(partial: bool) -> BatchResponse {
    let (data, resolved, omitted) = if partial {
        (Vec::new(), 0, vec!["rss"])
    } else {
        (
            vec![serde_json::json!({
                "id": "rss",
                "status": "success",
                "updatedTime": 1_780_000_000_000_u64,
                "items": []
            })],
            1,
            Vec::new(),
        )
    };
    serde_json::from_value(serde_json::json!({
        "data": data,
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": resolved,
            "partial": partial,
            "omittedSourceIds": omitted,
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["rss"],
                "columns": ["Technology"],
                "types": ["normal"],
                "since": 1_780_000_000_000_u64,
                "limit": 20
            }
        },
        "errors": []
    }))
    .unwrap()
}

fn source_items_request() -> SourceItemsRequest {
    SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    }
}

fn batch_request() -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: vec![" Technology ".into()],
        types: vec!["normal".into()],
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    }
}

#[test]
fn source_items_request_context_checks_id_since_and_limit_echo() {
    let response = source_items_response();
    assert!(
        response
            .validate_for_request(&source_items_request())
            .is_ok()
    );

    let mut wrong_id = source_items_request();
    wrong_id.expected_source_id = "other".into();
    assert!(response.validate_for_request(&wrong_id).is_err());

    let mut wrong_since = source_items_request();
    wrong_since.since = Some(serde_json::json!(1_780_000_000_001_u64));
    assert!(response.validate_for_request(&wrong_since).is_err());

    let mut wrong_limit = source_items_request();
    wrong_limit.limit = Some(30);
    assert!(response.validate_for_request(&wrong_limit).is_err());
}

#[test]
fn source_request_context_uses_effective_limit_for_single_and_batch_echo() {
    for (requested, effective) in [(1, 1), (100, 100), (101, 100), (1000, 100)] {
        let mut source_request = source_items_request();
        source_request.limit = Some(requested);
        assert_eq!(source_request.limit, Some(requested));
        assert_eq!(source_request.effective_limit(), Some(effective));
        let mut source_response = source_items_response();
        source_response.meta.limit = Some(effective);
        assert!(
            source_response
                .validate_for_request(&source_request)
                .is_ok()
        );

        let mut batch_request = batch_request();
        batch_request.limit = Some(requested);
        assert_eq!(batch_request.limit, Some(requested));
        assert_eq!(batch_request.effective_limit(), Some(effective));
        let mut batch_response = batch_response(false);
        batch_response.meta.filters.limit = Some(effective);
        assert!(batch_response.validate_for_request(&batch_request).is_ok());
    }

    let mut source_request = source_items_request();
    source_request.limit = Some(0);
    assert!(
        source_items_response()
            .validate_for_request(&source_request)
            .is_err()
    );

    let mut batch_request = batch_request();
    batch_request.limit = Some(0);
    assert!(
        batch_response(false)
            .validate_for_request(&batch_request)
            .is_err()
    );
}

#[test]
fn batch_request_context_checks_selector_echo_and_accepts_partial_empty_result() {
    let response = batch_response(false);
    assert!(response.validate_for_request(&batch_request()).is_ok());

    let mut selector_only = batch_request();
    selector_only.source_ids.clear();
    assert!(response.validate_for_request(&selector_only).is_ok());

    let mut wrong_sources = batch_request();
    wrong_sources.columns.clear();
    wrong_sources.types.clear();
    wrong_sources.source_ids = vec!["other".into()];
    let mut source_scoped_response = response.clone();
    source_scoped_response.meta.filters.columns.clear();
    source_scoped_response.meta.filters.types.clear();
    assert!(
        source_scoped_response
            .validate_for_request(&wrong_sources)
            .is_err()
    );

    let mut wrong_columns = batch_request();
    wrong_columns.columns = vec!["Other".into()];
    assert!(response.validate_for_request(&wrong_columns).is_err());

    let mut wrong_since = batch_request();
    wrong_since.since = Some(serde_json::json!(1_780_000_000_001_u64));
    assert!(response.validate_for_request(&wrong_since).is_err());

    let mut wrong_limit = batch_request();
    wrong_limit.limit = Some(30);
    assert!(response.validate_for_request(&wrong_limit).is_err());

    assert!(
        batch_response(true)
            .validate_for_request(&batch_request())
            .is_ok()
    );
}

#[test]
fn batch_request_context_rejects_unrelated_source_errors() {
    let mut response = batch_response(false);
    response.meta.partial = true;
    response.errors = vec![ApiError {
        code: Some("SOURCE_ERROR".into()),
        source_id: Some("unrelated-source".into()),
        message: "unrelated source failed".into(),
    }];
    assert!(response.validate_for_request(&batch_request()).is_err());

    response.errors[0].source_id = Some("rss".into());
    assert!(response.validate_for_request(&batch_request()).is_ok());
}

#[test]
fn selector_expansion_accepts_explicit_source_and_rejects_unscoped_mismatch() {
    let response: BatchResponse = serde_json::from_value(serde_json::json!({
        "data": [
            {
                "id": "source-a",
                "status": "empty",
                "updatedTime": 1_780_000_000_000_u64,
                "items": []
            },
            {
                "id": "source-b",
                "status": "empty",
                "updatedTime": 1_780_000_000_000_u64,
                "items": []
            }
        ],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 23,
            "resolvedSourceCount": 2,
            "partial": true,
            "omittedSourceIds": ["missing-source"],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["source-a", "source-b", "missing-source"],
                "columns": ["tech"],
                "types": ["realtime"],
                "limit": 20
            }
        },
        "errors": [{
            "code": "SOURCE_UNAVAILABLE",
            "sourceId": "missing-source",
            "message": "source unavailable"
        }]
    }))
    .expect("selector expansion fixture");

    let selector_only = SourceBatchRequest {
        source_ids: Vec::new(),
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: None,
        limit: Some(20),
        latest: false,
    };
    assert!(response.validate_for_request(&selector_only).is_ok());

    let explicit_source_with_selector = SourceBatchRequest {
        source_ids: vec!["source-a".into()],
        ..selector_only
    };
    assert!(
        response
            .validate_for_request(&explicit_source_with_selector)
            .is_ok()
    );

    let mut source_only_response = response;
    source_only_response.meta.filters.columns.clear();
    source_only_response.meta.filters.types.clear();
    let source_only_request = SourceBatchRequest {
        source_ids: vec!["source-a".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    assert!(
        source_only_response
            .validate_for_request(&source_only_request)
            .is_err()
    );
}

#[test]
fn selector_expansion_rejects_missing_explicit_source() {
    let response: BatchResponse = serde_json::from_value(serde_json::json!({
        "data": [{
            "id": "source-a",
            "status": "empty",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        }],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 1,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["source-a"],
                "columns": ["tech"],
                "types": ["realtime"],
                "limit": 20
            }
        },
        "errors": []
    }))
    .expect("selector expansion fixture");
    let request = SourceBatchRequest {
        source_ids: vec!["source-missing".into()],
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: None,
        limit: Some(20),
        latest: false,
    };

    assert!(response.validate_for_request(&request).is_err());

    let mut diagnosed_response = response.clone();
    diagnosed_response.meta.requested_source_count = 2;
    diagnosed_response.meta.partial = true;
    diagnosed_response.errors = vec![ApiError {
        code: Some("SOURCE_UNAVAILABLE".into()),
        source_id: Some("source-missing".into()),
        message: "source unavailable".into(),
    }];
    assert!(diagnosed_response.validate_for_request(&request).is_ok());

    diagnosed_response.meta.requested_source_count = 1;
    assert!(diagnosed_response.validate_for_request(&request).is_err());

    diagnosed_response.meta.requested_source_count = 2;
    diagnosed_response.errors[0].source_id = Some("unrelated-source".into());
    assert!(diagnosed_response.validate_for_request(&request).is_err());
}

#[test]
fn explicit_source_omission_needs_a_matching_source_diagnostic() {
    let mut response = batch_response(false);
    response.meta.filters.columns.clear();
    response.meta.filters.types.clear();
    response.meta.requested_source_count = 2;
    response.meta.partial = true;

    let request = SourceBatchRequest {
        source_ids: vec!["rss".into(), "missing-source".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };

    assert!(response.validate().is_ok());
    assert!(response.validate_for_request(&request).is_err());

    response.errors = vec![ApiError {
        code: None,
        source_id: None,
        message: "one source is unavailable".into(),
    }];
    response.meta.partial = true;
    assert!(response.validate_for_request(&request).is_err());

    response.errors[0].source_id = Some("another-source".into());
    assert!(response.validate_for_request(&request).is_err());

    response.errors[0].source_id = Some("missing-source".into());
    assert!(response.validate_for_request(&request).is_ok());

    response.meta.filters.source_ids = vec!["rss".into(), "unexpected-source".into()];
    response.meta.requested_source_count = 3;
    response.meta.resolved_source_count = 2;
    response.data.push(
        serde_json::from_value(serde_json::json!({
            "id": "unexpected-source",
            "status": "empty",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        }))
        .unwrap(),
    );
    assert!(response.validate().is_ok());
    assert!(response.validate_for_request(&request).is_err());
}
