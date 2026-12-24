use serde_json::{Value, json};
use siftivra_api::{
    FIXTURE_BASE_URL, FixtureResponse, FixtureTransport, HttpMethod, HttpTransport, RequestId,
    SourceBatchRequest, SourceItemsRequest, build_source_batch_request, build_source_items_request,
    decode_batch_for_request, decode_source_items_for_request,
};
use siftivra_contract::{SourceStatus, ValidationError};

#[path = "source_roundtrip/since_wire.rs"]
mod since_wire;

fn latest_batch_body() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": [{
            "id": "rss",
            "status": "success",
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
                "sourceIds": ["rss"],
                "columns": ["tech"],
                "types": ["realtime"],
                "since": 1_780_000_000_000_u64,
                "limit": 20
            }
        },
        "errors": []
    }))
    .expect("latest batch fixture JSON")
}

fn selector_only_partial_body() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": [{
            "id": "source-a",
            "status": "empty",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        }],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 2,
            "resolvedSourceCount": 1,
            "partial": true,
            "omittedSourceIds": ["missing-source"],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["source-a", "missing-source"],
                "columns": ["tech"],
                "types": ["realtime"],
                "limit": 20
            }
        },
        "errors": [{
            "code": "FUTURE_SOURCE_ERROR",
            "sourceId": "missing-source",
            "message": "source unavailable"
        }]
    }))
    .expect("selector-only partial fixture JSON")
}

fn multi_source_selector_partial_body() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": [
            {
                "id": "4hou",
                "status": "success",
                "updatedTime": 1_797_735_600_000_u64,
                "items": [{
                    "id": "4hou-story-1",
                    "title": "A systems engineering update",
                    "url": "https://example.test/4hou/story-1",
                    "pubDate": "2026-12-23T10:00:00Z"
                }]
            },
            {
                "id": "anquanke",
                "status": "success",
                "updatedTime": 1_797_735_500_000_u64,
                "items": [{
                    "id": "anquanke-story-1",
                    "title": "A security engineering update",
                    "url": "https://example.test/anquanke/story-1",
                    "pubDate": "2026-12-23T09:00:00Z"
                }]
            },
            {
                "id": "selector-extra",
                "status": "success",
                "updatedTime": 1_797_735_400_000_u64,
                "items": [{
                    "id": "selector-extra-story-1",
                    "title": "A selector-expanded update",
                    "url": "https://example.test/selector-extra/story-1",
                    "pubDate": "2026-12-23T08:00:00Z"
                }]
            }
        ],
        "meta": {
            "generatedAt": 1_797_735_600_000_u64,
            // Two explicit sources, one selector-added source, and one omission.
            "requestedSourceCount": 4,
            "resolvedSourceCount": 3,
            "partial": true,
            "omittedSourceIds": ["selector-unavailable"],
            "itemCount": 3,
            "unfilteredItemCount": 72,
            "filters": {
                "sourceIds": [
                    "4hou",
                    "anquanke",
                    "selector-extra",
                    "selector-unavailable"
                ],
                "columns": ["china"],
                "types": ["hottest"],
                "since": 1_699_891_200_000_u64,
                "limit": 20
            }
        },
        "errors": [{
            "code": "SOURCE_UNAVAILABLE",
            "sourceId": "selector-unavailable",
            "message": "source unavailable"
        }]
    }))
    .expect("multi-source selector partial fixture JSON")
}

fn source_items_body(include_optional_echo: bool) -> Vec<u8> {
    let mut body = json!({
        "data": {
            "id": "rss",
            "status": "stale-cache",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "sourceId": "rss",
            "status": "stale-cache",
            "itemCount": 0,
            "unfilteredItemCount": 0
        },
        "errors": [{
            "code": "FUTURE_SOURCE_ERROR",
            "sourceId": "rss",
            "message": "served from stale cache"
        }]
    });
    if include_optional_echo {
        body["meta"]["since"] = json!(1_780_000_000_000_u64);
        body["meta"]["limit"] = json!(20);
    }
    serde_json::to_vec(&body).expect("source-items fixture JSON")
}

fn latest_explicit_request() -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: Some(json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: true,
    }
}

fn selector_only_latest_request() -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids: Vec::new(),
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: None,
        limit: Some(20),
        latest: true,
    }
}

fn round_trip(
    request_id: RequestId,
    request: &SourceBatchRequest,
    body: Vec<u8>,
) -> (siftivra_api::HttpRequest, siftivra_contract::BatchResponse) {
    let built = build_source_batch_request(request_id, FIXTURE_BASE_URL, request)
        .expect("request builder accepts fixture request");
    let mut transport = FixtureTransport::new().batch(body);
    let response = transport
        .send(built.clone())
        .expect("fixture route responds");
    assert_eq!(response.request_id, request_id);
    let decoded = decode_batch_for_request(response, request).expect("request-aware decode");
    (built, decoded)
}

#[test]
fn latest_explicit_source_selector_round_trip_preserves_wire_keys_and_echo() {
    let request_context = latest_explicit_request();
    let (request, decoded) = round_trip(RequestId::new(41), &request_context, latest_batch_body());

    assert_eq!(request.method, HttpMethod::Post);
    assert_eq!(
        request.url,
        format!("{FIXTURE_BASE_URL}/api/v1/sources/batch")
    );
    let body: Value = serde_json::from_slice(&request.body).expect("builder body JSON");
    assert_eq!(body["sources"], json!(["rss"]));
    assert_eq!(body["column"], json!(["tech"]));
    assert_eq!(body["type"], json!(["realtime"]));
    assert_eq!(body["since"], json!(1_780_000_000_000_u64));
    assert_eq!(body["limit"], json!(20));
    assert_eq!(body["latest"], json!(true));
    assert_eq!(decoded.meta.filters.source_ids, ["rss"]);
    assert_eq!(decoded.meta.filters.columns, ["tech"]);
    assert_eq!(decoded.meta.filters.types, ["realtime"]);
}

#[test]
fn selector_only_latest_partial_round_trip_keeps_omitted_source_and_unknown_error() {
    let request_context = selector_only_latest_request();
    let (request, decoded) = round_trip(
        RequestId::new(42),
        &request_context,
        selector_only_partial_body(),
    );

    let body: Value = serde_json::from_slice(&request.body).expect("builder body JSON");
    assert!(body.get("sources").is_none());
    assert_eq!(body["column"], json!(["tech"]));
    assert_eq!(body["type"], json!(["realtime"]));
    assert_eq!(body["latest"], json!(true));
    assert!(decoded.meta.partial);
    assert_eq!(decoded.meta.omitted_source_ids, ["missing-source"]);
    assert_eq!(
        decoded.errors[0].code.as_deref(),
        Some("FUTURE_SOURCE_ERROR")
    );
    assert_eq!(
        decoded.errors[0].source_id.as_deref(),
        Some("missing-source")
    );
}

#[test]
fn latest_false_multi_source_selector_since_round_trip_checks_counts_and_echo() {
    let request_context = SourceBatchRequest {
        source_ids: vec!["4hou".into(), "anquanke".into()],
        columns: vec!["china".into()],
        types: vec!["hottest".into()],
        since: Some(json!("2023-11-14T00:00:00+08:00")),
        limit: Some(20),
        latest: false,
    };
    let built = build_source_batch_request(RequestId::new(44), FIXTURE_BASE_URL, &request_context)
        .expect("multi-source selector request builds");
    assert_eq!(built.method, HttpMethod::Post);
    assert_eq!(
        built.url,
        format!("{FIXTURE_BASE_URL}/api/v1/sources/batch")
    );
    let wire: Value = serde_json::from_slice(&built.body).expect("builder body JSON");
    assert_eq!(wire["sources"], json!(["4hou", "anquanke"]));
    assert_eq!(wire["column"], json!(["china"]));
    assert_eq!(wire["type"], json!(["hottest"]));
    assert_eq!(wire["since"], json!(1_699_891_200_000_u64));
    assert_eq!(wire["limit"], json!(20));
    assert!(wire.get("latest").is_none());

    let mut transport = FixtureTransport::new().batch(multi_source_selector_partial_body());
    let response = transport.send(built).expect("batch fixture route responds");
    assert_eq!(response.request_id, RequestId::new(44));
    let decoded = decode_batch_for_request(response.clone(), &request_context)
        .expect("normalized since and selector expansion decode");
    assert_eq!(decoded.meta.requested_source_count, 4);
    assert_eq!(decoded.meta.resolved_source_count, 3);
    assert_eq!(decoded.meta.item_count, 3);
    assert_eq!(decoded.meta.unfiltered_item_count, 72);
    assert!(decoded.meta.partial);
    assert_eq!(decoded.meta.omitted_source_ids, ["selector-unavailable"]);
    assert_eq!(
        decoded.meta.filters.source_ids,
        ["4hou", "anquanke", "selector-extra", "selector-unavailable"]
    );
    assert_eq!(decoded.meta.filters.columns, ["china"]);
    assert_eq!(decoded.meta.filters.types, ["hottest"]);
    assert_eq!(
        decoded.meta.filters.since,
        Some(json!(1_699_891_200_000_u64))
    );
    assert_eq!(decoded.meta.filters.limit, Some(20));
    assert_eq!(
        decoded.errors[0].source_id.as_deref(),
        Some("selector-unavailable")
    );

    let wrong_since = SourceBatchRequest {
        since: Some(json!("2023-11-15T00:00:00+08:00")),
        ..request_context
    };
    assert!(matches!(
        decode_batch_for_request(response, &wrong_since),
        Err(siftivra_api::DecodeError::ContractViolation {
            request_id,
            error: ValidationError::InvalidBatchMeta,
        }) if request_id == RequestId::new(44)
    ));
}

#[test]
fn selector_echo_mismatch_fails_closed_after_fixture_transport() {
    let request_context = selector_only_latest_request();
    let mut body: Value = serde_json::from_slice(&selector_only_partial_body())
        .expect("selector-only partial fixture JSON");
    body["meta"]["filters"]["columns"] = json!(["other"]);
    let built = build_source_batch_request(RequestId::new(43), FIXTURE_BASE_URL, &request_context)
        .expect("request builder accepts fixture request");
    let mut transport =
        FixtureTransport::new().batch(serde_json::to_vec(&body).expect("mismatched fixture JSON"));
    let response = transport.send(built).expect("fixture route responds");
    assert!(decode_batch_for_request(response, &request_context).is_err());
}

#[test]
fn latest_source_items_round_trip_preserves_get_query_echo_and_error_diagnostic() {
    let request_context = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: true,
    };
    let built = build_source_items_request(RequestId::new(51), FIXTURE_BASE_URL, &request_context)
        .expect("source-items request builder accepts fixture request");
    assert_eq!(built.method, HttpMethod::Get);
    assert_eq!(
        built.url,
        format!(
            "{FIXTURE_BASE_URL}/api/v1/sources/rss/items?latest=true&limit=20&since=1780000000000"
        )
    );

    let mut transport = FixtureTransport::new().route(
        HttpMethod::Get,
        built.url.clone(),
        FixtureResponse::ok(source_items_body(true)),
    );
    let response = transport.send(built).expect("fixture route responds");
    assert_eq!(response.request_id, RequestId::new(51));
    let decoded = decode_source_items_for_request(response, &request_context)
        .expect("source-items request-aware decode");
    assert_eq!(decoded.meta.source_id, "rss");
    assert_eq!(decoded.meta.limit, Some(20));
    assert_eq!(
        decoded.errors[0].code.as_deref(),
        Some("FUTURE_SOURCE_ERROR")
    );
}

#[test]
fn source_items_degraded_cache_round_trip_preserves_error_and_rejects_bad_echo() {
    let request_context = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    let built = build_source_items_request(RequestId::new(57), FIXTURE_BASE_URL, &request_context)
        .expect("degraded source-items request builder accepts fixture request");
    let mut body: Value =
        serde_json::from_slice(&source_items_body(true)).expect("source-items fixture JSON");
    body["data"]["status"] = json!("degraded-cache");
    body["meta"]["status"] = json!("degraded-cache");
    body["errors"] = json!([{
        "code": "UPSTREAM_PARTIAL",
        "sourceId": "rss",
        "message": "one upstream page was unavailable"
    }]);
    let mut transport = FixtureTransport::new().route(
        HttpMethod::Get,
        built.url.clone(),
        FixtureResponse::ok(serde_json::to_vec(&body).expect("degraded fixture JSON")),
    );
    let response = transport.send(built).expect("fixture route responds");
    let decoded = decode_source_items_for_request(response, &request_context)
        .expect("degraded source-items response decodes");
    assert_eq!(decoded.data.status, SourceStatus::DegradedCache);
    assert_eq!(decoded.meta.status, SourceStatus::DegradedCache);
    assert_eq!(decoded.errors[0].code.as_deref(), Some("UPSTREAM_PARTIAL"));
    assert_eq!(decoded.errors[0].source_id.as_deref(), Some("rss"));

    let mut mismatched_body = body;
    mismatched_body["meta"]["limit"] = json!(30);
    let mismatched_built =
        build_source_items_request(RequestId::new(58), FIXTURE_BASE_URL, &request_context)
            .expect("mismatched source-items request builder accepts fixture request");
    let mut mismatched_transport = FixtureTransport::new().route(
        HttpMethod::Get,
        mismatched_built.url.clone(),
        FixtureResponse::ok(
            serde_json::to_vec(&mismatched_body).expect("mismatched degraded fixture JSON"),
        ),
    );
    let mismatched_response = mismatched_transport
        .send(mismatched_built)
        .expect("mismatched fixture route responds");
    assert!(decode_source_items_for_request(mismatched_response, &request_context).is_err());
}

#[test]
fn source_items_source_echo_mismatch_fails_closed_after_fixture_transport() {
    let request_context = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let built = build_source_items_request(RequestId::new(52), FIXTURE_BASE_URL, &request_context)
        .expect("source-items request builder accepts fixture request");
    let mut body: Value =
        serde_json::from_slice(&source_items_body(true)).expect("source-items fixture JSON");
    body["data"]["id"] = json!("other");
    body["meta"]["sourceId"] = json!("other");
    let mut transport = FixtureTransport::new().route(
        HttpMethod::Get,
        built.url.clone(),
        FixtureResponse::ok(
            serde_json::to_vec(&body).expect("mismatched source-items fixture JSON"),
        ),
    );
    let response = transport.send(built).expect("fixture route responds");
    assert!(decode_source_items_for_request(response, &request_context).is_err());
}

#[test]
fn source_items_missing_optional_echo_is_compatible_only_when_request_omits_it() {
    let compatible_request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: None,
        limit: None,
        latest: false,
    };
    let compatible_builder =
        build_source_items_request(RequestId::new(53), FIXTURE_BASE_URL, &compatible_request)
            .expect("optional source-items request builder accepts fixture request");
    let mut compatible_transport = FixtureTransport::new().route(
        HttpMethod::Get,
        compatible_builder.url.clone(),
        FixtureResponse::ok(source_items_body(false)),
    );
    let compatible_response = compatible_transport
        .send(compatible_builder)
        .expect("fixture route responds");
    assert!(decode_source_items_for_request(compatible_response, &compatible_request).is_ok());

    let strict_request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    let strict_builder =
        build_source_items_request(RequestId::new(54), FIXTURE_BASE_URL, &strict_request)
            .expect("strict source-items request builder accepts fixture request");
    let mut strict_transport = FixtureTransport::new().route(
        HttpMethod::Get,
        strict_builder.url.clone(),
        FixtureResponse::ok(source_items_body(false)),
    );
    let strict_response = strict_transport
        .send(strict_builder)
        .expect("fixture route responds");
    assert!(decode_source_items_for_request(strict_response, &strict_request).is_err());
}

#[test]
fn effective_limit_clamp_round_trip_keeps_raw_limit_and_wire_echo_at_one_hundred() {
    let source_request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(json!(1_780_000_000_000_u64)),
        limit: Some(101),
        latest: false,
    };
    let source_built =
        build_source_items_request(RequestId::new(55), FIXTURE_BASE_URL, &source_request)
            .expect("source-items limit clamp request builds");
    assert_eq!(source_request.limit, Some(101));
    assert_eq!(
        source_built.url,
        format!("{FIXTURE_BASE_URL}/api/v1/sources/rss/items?limit=100&since=1780000000000")
    );
    let mut source_body: Value =
        serde_json::from_slice(&source_items_body(true)).expect("source-items fixture JSON");
    source_body["meta"]["limit"] = json!(100);
    let mut source_transport = FixtureTransport::new().route(
        HttpMethod::Get,
        source_built.url.clone(),
        FixtureResponse::ok(serde_json::to_vec(&source_body).expect("clamped source fixture")),
    );
    let source_response = source_transport
        .send(source_built)
        .expect("clamped source fixture responds");
    let source_decoded = decode_source_items_for_request(source_response, &source_request)
        .expect("clamped source echo decodes");
    assert_eq!(source_decoded.meta.limit, Some(100));

    let mut batch_request = latest_explicit_request();
    batch_request.limit = Some(101);
    let batch_built =
        build_source_batch_request(RequestId::new(56), FIXTURE_BASE_URL, &batch_request)
            .expect("batch limit clamp request builds");
    let mut batch_body: Value =
        serde_json::from_slice(&latest_batch_body()).expect("batch fixture JSON");
    batch_body["meta"]["filters"]["limit"] = json!(100);
    let mut batch_transport = FixtureTransport::new().route(
        HttpMethod::Post,
        batch_built.url.clone(),
        FixtureResponse::ok(serde_json::to_vec(&batch_body).expect("clamped batch fixture")),
    );
    let batch_response = batch_transport
        .send(batch_built.clone())
        .expect("clamped batch fixture responds");
    let batch_wire: Value = serde_json::from_slice(&batch_built.body).expect("batch body JSON");
    assert_eq!(batch_request.limit, Some(101));
    assert_eq!(batch_wire["limit"], json!(100));
    let batch_decoded = decode_batch_for_request(batch_response, &batch_request)
        .expect("clamped batch echo decodes");
    assert_eq!(batch_decoded.meta.filters.limit, Some(100));
}
