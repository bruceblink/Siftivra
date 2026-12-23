use serde_json::{Value, json};
use siftivra_api::{
    FIXTURE_BASE_URL, FixtureTransport, HttpMethod, HttpTransport, RequestId, SourceBatchRequest,
    build_source_batch_request, decode_batch_for_request,
};

#[test]
fn source_batch_accepts_a_matching_diagnostic_for_an_omitted_explicit_source() {
    let request_context = SourceBatchRequest {
        source_ids: vec!["rss".into(), "unavailable-source".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let request =
        build_source_batch_request(RequestId::new(42), FIXTURE_BASE_URL, &request_context)
            .expect("request builder accepts the explicit source list");
    let mut fixture = FixtureTransport::new().batch(explicit_source_error_body());
    let response = fixture
        .send(request.clone())
        .expect("local batch fixture responds");
    let decoded = decode_batch_for_request(response, &request_context)
        .expect("the source-specific diagnostic explains the omitted explicit source");

    assert_eq!(request.method, HttpMethod::Post);
    let body: Value = serde_json::from_slice(&request.body).expect("request body is JSON");
    assert_eq!(body["sources"], json!(["rss", "unavailable-source"]));
    assert_eq!(decoded.meta.filters.source_ids, ["rss"]);
    assert_eq!(decoded.errors.len(), 1);
    assert_eq!(
        decoded.errors[0].source_id.as_deref(),
        Some("unavailable-source")
    );
}

fn explicit_source_error_body() -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": [{
            "id": "rss",
            "status": "success",
            "updatedTime": 1_780_000_000_000_u64,
            "items": [{
                "id": "rss-item",
                "title": "A valid source response",
                "url": "https://example.test/rss-item"
            }]
        }],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 2,
            "resolvedSourceCount": 1,
            "partial": true,
            "omittedSourceIds": [],
            "itemCount": 1,
            "unfilteredItemCount": 1,
            "filters": {
                "sourceIds": ["rss"],
                "columns": [],
                "types": [],
                "limit": 20
            }
        },
        "errors": [{
            "code": "SOURCE_UNAVAILABLE",
            "sourceId": "unavailable-source",
            "message": "source unavailable"
        }]
    }))
    .expect("explicit source diagnostic fixture JSON")
}
