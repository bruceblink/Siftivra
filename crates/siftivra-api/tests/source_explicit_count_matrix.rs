use serde_json::{Value, json};
use siftivra_api::{
    FIXTURE_BASE_URL, FixtureTransport, HttpMethod, HttpTransport, RequestId, SourceBatchRequest,
    build_source_batch_request, decode_batch_for_request,
};
use siftivra_contract::SourceStatus;

fn source_ids() -> Vec<String> {
    (0..100).map(|index| format!("source-{index:03}")).collect()
}

fn source(id: &str, index: usize) -> Value {
    let status = match index % 5 {
        0 => "success",
        1 => "cache",
        2 => "degraded-cache",
        3 => "stale-cache",
        _ => "empty",
    };
    json!({
        "id": id,
        "status": status,
        "updatedTime": 1_780_000_000_000_u64,
        "items": []
    })
}

fn batch_body(
    request_id_count: usize,
    returned_ids: &[String],
    selected_ids: &[String],
    omitted_ids: &[String],
    errors: Vec<Value>,
    column: Vec<String>,
    type_filter: Vec<String>,
) -> Vec<u8> {
    let data = returned_ids
        .iter()
        .enumerate()
        .map(|(index, id)| source(id, index))
        .collect::<Vec<_>>();
    serde_json::to_vec(&json!({
        "data": data,
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": request_id_count,
            "resolvedSourceCount": returned_ids.len(),
            "partial": !omitted_ids.is_empty() || !errors.is_empty(),
            "omittedSourceIds": omitted_ids,
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": selected_ids,
                "columns": column,
                "types": type_filter,
                "limit": 20
            }
        },
        "errors": errors
    }))
    .expect("source batch fixture should encode")
}

fn explicit_request(source_ids: Vec<String>) -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids,
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    }
}

fn decode_matrix_response(
    request_id: RequestId,
    request: &SourceBatchRequest,
    body: Vec<u8>,
) -> (siftivra_api::HttpRequest, siftivra_contract::BatchResponse) {
    let built = build_source_batch_request(request_id, FIXTURE_BASE_URL, request)
        .expect("a unique explicit matrix request builds");
    let mut fixture = FixtureTransport::new().batch(body);
    let response = fixture.send(built.clone()).expect("fixture responds");
    assert_eq!(response.request_id, request_id);
    let decoded = decode_batch_for_request(response, request).expect("matrix fixture validates");
    (built, decoded)
}

#[test]
fn explicit_source_matrix_round_trip_preserves_one_hundred_sources_and_statuses() {
    let requested = source_ids();
    let body = batch_body(
        requested.len(),
        &requested,
        &requested,
        &[],
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let request_context = explicit_request(requested.clone());
    let (built, decoded) = decode_matrix_response(RequestId::new(101), &request_context, body);

    assert_eq!(built.method, HttpMethod::Post);
    let wire: Value = serde_json::from_slice(&built.body).expect("batch request JSON");
    assert_eq!(wire["sources"], json!(requested));
    assert_eq!(wire["limit"], json!(20));
    assert!(wire.get("latest").is_none());
    assert_eq!(decoded.data.len(), 100);
    assert_eq!(decoded.meta.requested_source_count, 100);
    assert_eq!(decoded.meta.filters.source_ids.len(), 100);
    assert_eq!(
        decoded
            .data
            .iter()
            .filter(|entry| entry.status == SourceStatus::Success)
            .count(),
        20
    );
    assert_eq!(
        decoded
            .data
            .iter()
            .filter(|entry| entry.status == SourceStatus::Cache)
            .count(),
        20
    );
    assert_eq!(
        decoded
            .data
            .iter()
            .filter(|entry| entry.status == SourceStatus::DegradedCache)
            .count(),
        20
    );
    assert_eq!(
        decoded
            .data
            .iter()
            .filter(|entry| entry.status == SourceStatus::StaleCache)
            .count(),
        20
    );
    assert_eq!(
        decoded
            .data
            .iter()
            .filter(|entry| entry.status == SourceStatus::Empty)
            .count(),
        20
    );
}

#[test]
fn explicit_source_matrix_accepts_a_partial_batch_with_a_matching_diagnostic() {
    let mut requested = source_ids();
    requested[99] = "retired-source".into();
    let selected = requested[..99].to_vec();
    let returned = selected[..98].to_vec();
    let omitted = vec![selected[98].clone()];
    let errors = omitted
        .iter()
        .map(|id| {
            json!({
                "code": "SOURCE_UNAVAILABLE",
                "sourceId": id,
                "message": "source read timed out"
            })
        })
        .chain(std::iter::once(json!({
            "code": "SOURCE_UNAVAILABLE",
            "sourceId": "retired-source",
            "message": "source is unknown to the remote catalog"
        })))
        .collect();
    let body = batch_body(
        requested.len(),
        &returned,
        &selected,
        &omitted,
        errors,
        Vec::new(),
        Vec::new(),
    );

    let (_built, decoded) =
        decode_matrix_response(RequestId::new(102), &explicit_request(requested), body);
    assert!(decoded.meta.partial);
    assert_eq!(decoded.data.len(), 98);
    assert_eq!(decoded.meta.requested_source_count, 100);
    assert_eq!(decoded.meta.omitted_source_ids, omitted);
    assert_eq!(decoded.errors.len(), 2);
}

#[test]
fn explicit_source_matrix_accepts_a_selected_timeout_without_a_diagnostic() {
    let requested = source_ids();
    let returned = requested[..99].to_vec();
    let omitted = vec![requested[99].clone()];
    let body = batch_body(
        requested.len(),
        &returned,
        &requested,
        &omitted,
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );

    let (_built, decoded) =
        decode_matrix_response(RequestId::new(106), &explicit_request(requested), body);
    assert!(decoded.meta.partial);
    assert_eq!(decoded.meta.requested_source_count, 100);
    assert_eq!(decoded.data.len(), 99);
    assert_eq!(decoded.meta.omitted_source_ids, omitted);
    assert!(decoded.errors.is_empty());
}

#[test]
fn explicit_source_matrix_rejects_an_inflated_requested_count() {
    let mut requested = source_ids();
    requested[99] = "retired-source".into();
    let selected = requested[..99].to_vec();
    let returned = selected[..98].to_vec();
    let omitted = vec![selected[98].clone()];
    let errors = omitted
        .iter()
        .map(|id| {
            json!({
                "code": "SOURCE_UNAVAILABLE",
                "sourceId": id,
                "message": "source read timed out"
            })
        })
        .chain(std::iter::once(json!({
            "code": "SOURCE_UNAVAILABLE",
            "sourceId": "retired-source",
            "message": "source is unknown to the remote catalog"
        })))
        .collect();
    let body = batch_body(
        requested.len() + 1,
        &returned,
        &selected,
        &omitted,
        errors,
        Vec::new(),
        Vec::new(),
    );
    let built = build_source_batch_request(
        RequestId::new(103),
        FIXTURE_BASE_URL,
        &explicit_request(requested.clone()),
    )
    .expect("explicit matrix request builds");
    let mut fixture = FixtureTransport::new().batch(body);
    let response = fixture.send(built).expect("fixture responds");

    assert!(decode_batch_for_request(response, &explicit_request(requested)).is_err());
}

#[test]
fn explicit_source_matrix_rejects_an_unselected_explicit_source_without_a_diagnostic() {
    let requested = source_ids();
    let selected = requested[..99].to_vec();
    let returned = selected.clone();
    let global_errors = vec![json!({
        "code": "BATCH_DEGRADED",
        "message": "the request returned a partial source set"
    })];
    let body = batch_body(
        requested.len(),
        &returned,
        &selected,
        &[],
        global_errors,
        Vec::new(),
        Vec::new(),
    );
    let built = build_source_batch_request(
        RequestId::new(104),
        FIXTURE_BASE_URL,
        &explicit_request(requested.clone()),
    )
    .expect("explicit matrix request builds");
    let mut fixture = FixtureTransport::new().batch(body);
    let response = fixture.send(built).expect("fixture responds");

    assert!(decode_batch_for_request(response, &explicit_request(requested)).is_err());
}

#[test]
fn selector_expansion_keeps_the_existing_minimum_count_rule() {
    let request = SourceBatchRequest {
        source_ids: vec!["source-000".into()],
        columns: vec!["technology".into()],
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let selected = vec!["source-000".into(), "source-expanded".into()];
    let returned = vec!["source-000".into()];
    let omitted = vec!["source-expanded".into()];
    let errors = vec![json!({
        "code": "SOURCE_UNAVAILABLE",
        "sourceId": "source-expanded",
        "message": "source read timed out"
    })];
    let body = batch_body(
        2,
        &returned,
        &selected,
        &omitted,
        errors,
        vec!["technology".into()],
        Vec::new(),
    );
    let built = build_source_batch_request(RequestId::new(105), FIXTURE_BASE_URL, &request)
        .expect("selector request builds");
    let mut fixture = FixtureTransport::new().batch(body);
    let response = fixture.send(built).expect("fixture responds");

    let decoded = decode_batch_for_request(response, &request)
        .expect("selector-expanded sources retain count minimum behavior");
    assert_eq!(decoded.meta.requested_source_count, 2);
    assert_eq!(decoded.meta.omitted_source_ids, omitted);
    assert_eq!(decoded.data.len(), 1);
}
