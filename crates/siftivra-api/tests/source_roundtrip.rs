use serde_json::{Value, json};
use siftivra_api::{
    FIXTURE_BASE_URL, FixtureTransport, HttpMethod, HttpTransport, RequestId, SourceBatchRequest,
    build_source_batch_request, decode_batch_for_request,
};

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
