use serde_json::{Value, json};
use siftivra_api::{
    FixtureResponse, FixtureTransport, HttpMethod, HttpTransport, RequestId, SourceBatchRequest,
    SourceItemsRequest, build_source_batch_request, build_source_items_request,
    decode_batch_for_request, decode_source_items_for_request,
};

fn source_items_body(since: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": {
            "id": "rss",
            "status": "empty",
            "updatedTime": 31_536_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 31_536_000_000_u64,
            "sourceId": "rss",
            "status": "empty",
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "since": since
        },
        "errors": []
    }))
    .expect("source-items response JSON")
}

fn source_batch_body(since: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": [{
            "id": "rss",
            "status": "empty",
            "updatedTime": 31_536_000_000_u64,
            "items": []
        }],
        "meta": {
            "generatedAt": 31_536_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 1,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["rss"],
                "columns": [],
                "types": [],
                "since": since
            }
        },
        "errors": []
    }))
    .expect("source-batch response JSON")
}

#[test]
fn source_items_since_wire_value_keeps_the_validated_echo_in_milliseconds() {
    let request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(json!("1971-01-01")),
        limit: None,
        latest: false,
    };
    let built = build_source_items_request(RequestId::new(51), "https://fixture.test", &request)
        .expect("valid source-items request");
    assert!(built.url.ends_with("since=1971-01-01T00%3A00%3A00.000Z"));

    let mut matching = FixtureTransport::new().route(
        HttpMethod::Get,
        built.url.clone(),
        FixtureResponse::ok(source_items_body(json!(31_536_000_000_u64))),
    );
    let response = matching
        .send(built.clone())
        .expect("matching echo response");
    decode_source_items_for_request(response, &request).expect("canonical millisecond echo");

    let mut wrong = FixtureTransport::new().route(
        HttpMethod::Get,
        built.url.clone(),
        FixtureResponse::ok(source_items_body(json!(31_536_000_000_000_u64))),
    );
    let response = wrong.send(built).expect("wrong echo response");
    assert!(decode_source_items_for_request(response, &request).is_err());
}

#[test]
fn source_batch_since_wire_value_keeps_the_validated_echo_in_milliseconds() {
    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(json!("1971-01-01")),
        limit: None,
        latest: false,
    };
    let built = build_source_batch_request(RequestId::new(52), "https://fixture.test", &request)
        .expect("valid source-batch request");
    let wire_body: Value = serde_json::from_slice(&built.body).expect("request JSON body");
    assert_eq!(wire_body["since"], json!("1971-01-01T00:00:00.000Z"));

    let mut matching = FixtureTransport::new().batch(source_batch_body(json!(31_536_000_000_u64)));
    let response = matching
        .send(built.clone())
        .expect("matching echo response");
    decode_batch_for_request(response, &request).expect("canonical millisecond echo");

    let mut wrong = FixtureTransport::new().batch(source_batch_body(json!(31_536_000_000_000_u64)));
    let response = wrong.send(built).expect("wrong echo response");
    assert!(decode_batch_for_request(response, &request).is_err());
}
