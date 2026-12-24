use serde_json::{Value, json};
use siftivra_api::{
    DecodeError, FIXTURE_BASE_URL, FixtureTransport, HttpMethod, HttpTransport, RequestId,
    SourceBatchRequest, build_source_batch_request, decode_batch_for_request,
};
use siftivra_contract::{SourceStatus, ValidationError};

const RAW_SINCE: &str = "2023-11-14T00:00:00+08:00";
const CANONICAL_SINCE_MS: u64 = 1_699_891_200_000;
const RAW_LIMIT: usize = 101;
const EFFECTIVE_LIMIT: usize = 100;

#[derive(Clone, Copy, Debug)]
enum RequestShape {
    Explicit,
    SelectorOnly,
    Mixed,
}

#[derive(Clone, Copy, Debug)]
enum ResponseShape {
    Complete,
    SourceError,
    GenericError,
}

fn request(shape: RequestShape, response_shape: ResponseShape, latest: bool) -> SourceBatchRequest {
    let (source_ids, columns, types) = match shape {
        RequestShape::Explicit if matches!(response_shape, ResponseShape::SourceError) => (
            vec!["source-a".into(), "missing-source".into()],
            Vec::new(),
            Vec::new(),
        ),
        RequestShape::Explicit => (
            vec!["source-a".into(), "source-b".into()],
            Vec::new(),
            Vec::new(),
        ),
        RequestShape::SelectorOnly => (Vec::new(), vec!["tech".into()], vec!["realtime".into()]),
        RequestShape::Mixed => (
            vec!["source-a".into()],
            vec!["tech".into()],
            vec!["realtime".into()],
        ),
    };

    SourceBatchRequest {
        source_ids,
        columns,
        types,
        since: Some(json!(RAW_SINCE)),
        limit: Some(RAW_LIMIT),
        latest,
    }
}

fn selector_expands_sources(request: &SourceBatchRequest) -> bool {
    request.source_ids.is_empty() || !request.columns.is_empty() || !request.types.is_empty()
}

fn source(id: &str) -> Value {
    json!({
        "id": id,
        "status": "empty",
        "updatedTime": 1_780_000_000_000_u64,
        "items": []
    })
}

fn response_body(request: &SourceBatchRequest, response_shape: ResponseShape) -> Value {
    let (selected_ids, returned_ids, omitted_ids, requested_count, partial, errors) =
        match (request.source_ids.is_empty(), response_shape) {
            (_, ResponseShape::Complete) => {
                let ids = if selector_expands_sources(request) {
                    vec!["source-a", "source-b"]
                } else {
                    request.source_ids.iter().map(String::as_str).collect()
                };
                (ids.clone(), ids, Vec::new(), 2, false, Vec::new())
            }
            (false, ResponseShape::SourceError) if !selector_expands_sources(request) => (
                vec!["source-a"],
                vec!["source-a"],
                Vec::new(),
                2,
                true,
                vec![json!({
                    "code": "SOURCE_UNAVAILABLE",
                    "sourceId": "missing-source",
                    "message": "source unavailable"
                })],
            ),
            (_, ResponseShape::SourceError) => (
                vec!["source-a", "missing-source"],
                vec!["source-a"],
                vec!["missing-source"],
                2,
                true,
                vec![json!({
                    "code": "SOURCE_UNAVAILABLE",
                    "sourceId": "missing-source",
                    "message": "source unavailable"
                })],
            ),
            (_, ResponseShape::GenericError) => {
                let ids = if selector_expands_sources(request) {
                    vec!["source-a", "source-b"]
                } else {
                    request.source_ids.iter().map(String::as_str).collect()
                };
                let requested_count = ids.len();
                (
                    ids.clone(),
                    ids,
                    Vec::new(),
                    requested_count,
                    true,
                    vec![json!({
                        "code": "UPSTREAM_UNAVAILABLE",
                        "message": "remote source service is temporarily unavailable"
                    })],
                )
            }
        };
    let data = returned_ids.iter().map(|id| source(id)).collect::<Vec<_>>();

    json!({
        "data": data,
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": requested_count,
            "resolvedSourceCount": returned_ids.len(),
            "partial": partial,
            "omittedSourceIds": omitted_ids,
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": selected_ids,
                "columns": request.columns,
                "types": request.types,
                "since": CANONICAL_SINCE_MS,
                "limit": EFFECTIVE_LIMIT
            }
        },
        "errors": errors
    })
}

fn round_trip(
    request_id: RequestId,
    request: &SourceBatchRequest,
    body: Value,
) -> (siftivra_api::HttpRequest, siftivra_contract::BatchResponse) {
    let built = build_source_batch_request(request_id, FIXTURE_BASE_URL, request)
        .expect("request shape builds");
    let mut fixture = FixtureTransport::new()
        .batch(serde_json::to_vec(&body).expect("mock SourceBatch response encodes"));
    let response = fixture
        .send(built.clone())
        .expect("SourceBatch fixture responds");
    assert_eq!(response.request_id, request_id);
    let decoded = decode_batch_for_request(response, request).expect("request echo validates");
    (built, decoded)
}

#[test]
fn source_batch_request_shape_latest_and_response_matrix_round_trips() {
    let request_shapes = [
        RequestShape::Explicit,
        RequestShape::SelectorOnly,
        RequestShape::Mixed,
    ];
    let response_shapes = [
        ResponseShape::Complete,
        ResponseShape::SourceError,
        ResponseShape::GenericError,
    ];

    let mut request_id = 70;
    for shape in request_shapes {
        for latest in [false, true] {
            for response_shape in response_shapes {
                let context = request(shape, response_shape, latest);
                let body = response_body(&context, response_shape);
                let (built, decoded) = round_trip(RequestId::new(request_id), &context, body);
                let wire: Value = serde_json::from_slice(&built.body).expect("builder body JSON");

                assert_eq!(built.method, HttpMethod::Post);
                if context.source_ids.is_empty() {
                    assert!(wire.get("sources").is_none());
                } else {
                    assert_eq!(wire["sources"], json!(context.source_ids));
                }
                if context.columns.is_empty() {
                    assert!(wire.get("column").is_none());
                } else {
                    assert_eq!(wire["column"], json!(context.columns));
                }
                if context.types.is_empty() {
                    assert!(wire.get("type").is_none());
                } else {
                    assert_eq!(wire["type"], json!(context.types));
                }
                assert_eq!(wire["since"], json!(CANONICAL_SINCE_MS));
                assert_eq!(wire["limit"], json!(EFFECTIVE_LIMIT));
                assert_eq!(
                    wire.get("latest").and_then(Value::as_bool),
                    latest.then_some(true)
                );
                assert_eq!(decoded.meta.filters.since, Some(json!(CANONICAL_SINCE_MS)));
                assert_eq!(decoded.meta.filters.limit, Some(EFFECTIVE_LIMIT));

                match response_shape {
                    ResponseShape::Complete => {
                        assert!(!decoded.meta.partial);
                        assert!(decoded.errors.is_empty());
                        assert!(decoded.meta.omitted_source_ids.is_empty());
                        assert!(
                            decoded
                                .data
                                .iter()
                                .all(|item| item.status == SourceStatus::Empty)
                        );
                    }
                    ResponseShape::SourceError => {
                        assert!(decoded.meta.partial);
                        assert_eq!(decoded.errors.len(), 1);
                        assert_eq!(
                            decoded.errors[0].source_id.as_deref(),
                            Some("missing-source")
                        );
                        if context.columns.is_empty() && context.types.is_empty() {
                            assert!(decoded.meta.omitted_source_ids.is_empty());
                            assert_eq!(decoded.meta.filters.source_ids, ["source-a"]);
                            assert_eq!(context.source_ids, ["source-a", "missing-source"]);
                        } else {
                            assert_eq!(decoded.meta.omitted_source_ids, ["missing-source"]);
                            assert_eq!(
                                decoded.meta.filters.source_ids,
                                ["source-a", "missing-source"]
                            );
                        }
                    }
                    ResponseShape::GenericError => {
                        assert!(decoded.meta.partial);
                        assert_eq!(decoded.errors.len(), 1);
                        assert_eq!(decoded.errors[0].source_id, None);
                        assert!(decoded.meta.omitted_source_ids.is_empty());
                    }
                }
                request_id += 1;
            }
        }
    }
}

#[test]
fn source_batch_rejects_each_changed_request_echo_independently() {
    let context = request(RequestShape::Mixed, ResponseShape::Complete, true);
    let body = response_body(&context, ResponseShape::Complete);

    let explicit_context = request(RequestShape::Explicit, ResponseShape::Complete, true);
    let mut wrong_source_scope = response_body(&explicit_context, ResponseShape::Complete);
    wrong_source_scope["meta"]["filters"]["sourceIds"][0] = json!("other-source");
    wrong_source_scope["data"][0]["id"] = json!("other-source");
    let built = build_source_batch_request(RequestId::new(90), FIXTURE_BASE_URL, &explicit_context)
        .expect("explicit request builds");
    let mut fixture = FixtureTransport::new().batch(
        serde_json::to_vec(&wrong_source_scope).expect("single-field source mismatch response"),
    );
    let response = fixture.send(built).expect("SourceBatch fixture responds");
    assert!(matches!(
        decode_batch_for_request(response, &explicit_context),
        Err(DecodeError::ContractViolation {
            request_id,
            error: ValidationError::InvalidBatchMeta,
        }) if request_id == RequestId::new(90)
    ));

    let mut wrong_column = body.clone();
    wrong_column["meta"]["filters"]["columns"] = json!(["other"]);
    let mut wrong_type = body.clone();
    wrong_type["meta"]["filters"]["types"] = json!(["normal"]);
    let mut wrong_since = body.clone();
    wrong_since["meta"]["filters"]["since"] = json!(CANONICAL_SINCE_MS + 1);
    let mut wrong_limit = body;
    wrong_limit["meta"]["filters"]["limit"] = json!(EFFECTIVE_LIMIT - 1);

    for (index, invalid_echo) in [wrong_column, wrong_type, wrong_since, wrong_limit]
        .into_iter()
        .enumerate()
    {
        let request_id = RequestId::new(91 + index as u64);
        let built = build_source_batch_request(request_id, FIXTURE_BASE_URL, &context)
            .expect("invalid echo fixture request builds");
        let mut fixture = FixtureTransport::new().batch(
            serde_json::to_vec(&invalid_echo).expect("single-field mismatch response encodes"),
        );
        let response = fixture.send(built).expect("SourceBatch fixture responds");
        assert!(
            matches!(
                decode_batch_for_request(response, &context),
                Err(DecodeError::ContractViolation {
                    request_id: actual,
                    error: ValidationError::InvalidBatchMeta,
                }) if actual == request_id
            ),
            "independent echo mismatch at index {index} must fail"
        );
    }
}

#[test]
fn source_batch_missing_optional_echo_is_allowed_only_when_the_request_omits_it() {
    let mut context = request(RequestShape::Explicit, ResponseShape::Complete, false);
    context.since = None;
    context.limit = None;
    let mut body = response_body(&context, ResponseShape::Complete);
    body["meta"]["filters"]
        .as_object_mut()
        .unwrap()
        .remove("since");
    body["meta"]["filters"]
        .as_object_mut()
        .unwrap()
        .remove("limit");

    let built = build_source_batch_request(RequestId::new(100), FIXTURE_BASE_URL, &context)
        .expect("request without optional filters builds");
    let mut fixture = FixtureTransport::new()
        .batch(serde_json::to_vec(&body).expect("response without optional echoes"));
    let response = fixture.send(built).expect("SourceBatch fixture responds");
    assert!(decode_batch_for_request(response, &context).is_ok());

    for (index, field) in ["since", "limit"].into_iter().enumerate() {
        let strict_context = match field {
            "since" => SourceBatchRequest {
                since: Some(json!(RAW_SINCE)),
                ..context.clone()
            },
            "limit" => SourceBatchRequest {
                limit: Some(RAW_LIMIT),
                ..context.clone()
            },
            _ => unreachable!("test lists only optional filter fields"),
        };
        let request_id = RequestId::new(101 + index as u64);
        let built = build_source_batch_request(request_id, FIXTURE_BASE_URL, &strict_context)
            .expect("request with required echo builds");
        let mut fixture = FixtureTransport::new()
            .batch(serde_json::to_vec(&body).expect("response missing requested echo"));
        let response = fixture.send(built).expect("SourceBatch fixture responds");
        assert!(
            decode_batch_for_request(response, &strict_context).is_err(),
            "missing filters.{field} must fail when it was requested"
        );
    }
}
