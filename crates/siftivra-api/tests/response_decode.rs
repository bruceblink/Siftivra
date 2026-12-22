use std::collections::BTreeMap;

use serde_json::Value;
use siftivra_api::{
    DEFAULT_RESPONSE_BODY_LIMIT, DecodeError, HttpResponse, RequestId, SourceBatchRequest,
    SourceItemsRequest, decode_batch, decode_batch_for_request, decode_node, decode_source_items,
    decode_source_items_for_request, decode_sources,
};
use siftivra_contract::ValidationError;

fn response(request_id: u64, status: u16, body: impl AsRef<[u8]>) -> HttpResponse {
    HttpResponse {
        request_id: RequestId::new(request_id),
        status,
        headers: BTreeMap::new(),
        body: body.as_ref().to_vec(),
    }
}

fn valid_batch_body() -> &'static [u8] {
    br#"{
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
    }"#
}

#[test]
fn valid_batch_is_decoded_and_validated_before_return() {
    let decoded = decode_batch(response(1, 200, valid_batch_body())).expect("valid batch");

    assert_eq!(decoded.data.len(), 1);
    assert_eq!(decoded.data[0].id, "rss");
    assert_eq!(decoded.data[0].items.len(), 1);
}

#[test]
fn batch_decoder_preserves_unknown_error_codes() {
    let mut body: Value = serde_json::from_slice(valid_batch_body()).expect("batch fixture JSON");
    body["meta"]["partial"] = Value::Bool(true);
    body["errors"] = serde_json::json!([{
        "code": "FUTURE_SOURCE_ERROR",
        "sourceId": "rss",
        "message": "future diagnostic"
    }]);

    let decoded = decode_batch(response(
        11,
        200,
        serde_json::to_vec(&body).expect("encode batch fixture"),
    ))
    .expect("unknown error code remains a valid opaque diagnostic");
    assert_eq!(
        decoded.errors[0].code.as_deref(),
        Some("FUTURE_SOURCE_ERROR")
    );
}

#[test]
fn malformed_json_returns_an_invalid_json_decode_error() {
    let error = decode_batch(response(2, 200, br#"{"data":"#)).unwrap_err();

    assert!(matches!(
        error,
        DecodeError::InvalidJson { request_id, .. } if request_id == RequestId::new(2)
    ));
}

#[test]
fn contract_violation_returns_a_contract_decode_error() {
    let body = String::from_utf8(valid_batch_body().to_vec())
        .expect("batch fixture is UTF-8")
        .replace("https://example.test/article-1", "javascript:alert(1)");
    let error = decode_batch(response(3, 200, body.as_bytes())).unwrap_err();

    assert_eq!(
        error,
        DecodeError::ContractViolation {
            request_id: RequestId::new(3),
            error: ValidationError::InvalidItemUrl,
        }
    );
}

#[test]
fn response_decoder_rejects_non_object_news_item_extra() {
    let mut body: Value = serde_json::from_slice(valid_batch_body()).expect("batch fixture JSON");
    body["data"][0]["items"][0]["extra"] = serde_json::json!("invalid");
    let error = decode_batch(response(
        35,
        200,
        serde_json::to_vec(&body).expect("encode invalid extra fixture"),
    ))
    .unwrap_err();

    assert!(matches!(
        error,
        DecodeError::ContractViolation {
            request_id,
            error: ValidationError::InvalidItemExtra,
            ..
        } if request_id == RequestId::new(35)
    ));
}

#[test]
fn response_decoder_validates_known_extra_fields_and_keeps_unknown_fields() {
    let mut body: Value = serde_json::from_slice(valid_batch_body()).expect("batch fixture JSON");
    body["data"][0]["items"][0]["extra"] = serde_json::json!({
        "hover": "hover text",
        "date": 1_780_000_000_000_u64,
        "info": false,
        "diff": 1.5,
        "icon": {"url": "icon.svg", "scale": 1.0},
        "futureField": "kept"
    });
    let decoded = decode_batch(response(
        36,
        200,
        serde_json::to_vec(&body).expect("encode valid extra fixture"),
    ))
    .expect("valid known extra fields must decode");
    assert_eq!(
        decoded.data[0].items[0]
            .extra
            .as_ref()
            .and_then(|extra| extra.get("futureField")),
        Some(&serde_json::json!("kept"))
    );

    body["data"][0]["items"][0]["extra"] = serde_json::json!({"hover": 1});
    assert!(matches!(
        decode_batch(response(
            37,
            200,
            serde_json::to_vec(&body).expect("encode invalid known extra fixture"),
        )),
        Err(DecodeError::ContractViolation {
            request_id,
            error: ValidationError::InvalidItemExtra,
            ..
        }) if request_id == RequestId::new(37)
    ));
}

#[test]
fn non_success_status_is_rejected_before_json_decode() {
    let error = decode_batch(response(4, 503, b"not-json")).unwrap_err();

    assert_eq!(
        error,
        DecodeError::UnexpectedStatus {
            request_id: RequestId::new(4),
            status: 503,
        }
    );
}

#[test]
fn empty_body_is_rejected_before_json_decode() {
    let error = decode_batch(response(5, 204, [])).unwrap_err();

    assert_eq!(
        error,
        DecodeError::EmptyBody {
            request_id: RequestId::new(5),
        }
    );
}

#[test]
fn oversized_body_is_rejected_before_json_decode() {
    let body = vec![b'x'; DEFAULT_RESPONSE_BODY_LIMIT + 1];
    let error = decode_batch(response(6, 200, body)).unwrap_err();

    assert_eq!(
        error,
        DecodeError::BodyTooLarge {
            request_id: RequestId::new(6),
            limit: DEFAULT_RESPONSE_BODY_LIMIT,
            actual: DEFAULT_RESPONSE_BODY_LIMIT + 1,
        }
    );
}

#[test]
fn all_discovery_entry_points_use_the_same_decode_boundary() {
    let node = response(
        7,
        200,
        br#"{
            "data": {
                "node": {
                    "id": "node-a",
                    "name": "LatestNews",
                    "version": "1.0.0",
                    "homepage": "https://news.example.test"
                },
                "apiBasePath": "/api/v1",
                "endpoints": {},
                "connections": null,
                "sources": [],
                "columns": []
            },
            "meta": {"generatedAt": 1780000000000},
            "errors": []
        }"#,
    );
    let sources = response(
        8,
        200,
        br#"{
            "data": {
                "sources": [{
                    "id": "rss",
                    "name": "Example source",
                    "interval": 60,
                    "color": "primary",
                    "type": "normal",
                    "disabled": false,
                    "column": null,
                    "columnName": null,
                    "title": null,
                    "description": null,
                    "home": "https://example.test",
                    "redirectTo": null,
                    "disableReason": null
                }],
                "columns": []
            },
            "meta": {
                "generatedAt": 1780000000000,
                "sourceCount": 1,
                "redirectCount": 0,
                "disabledCount": 0,
                "columnCount": 0
            },
            "errors": []
        }"#,
    );
    let source_items = response(
        9,
        200,
        br#"{
            "data": {
                "id": "rss",
                "status": "empty",
                "updatedTime": 1780000000000,
                "items": []
            },
            "meta": {
                "generatedAt": 1780000000000,
                "sourceId": "rss",
                "status": "empty",
                "itemCount": 0,
                "unfilteredItemCount": 0,
                "limit": 20
            },
            "errors": []
        }"#,
    );

    assert_eq!(
        decode_node(node).expect("valid node").data.node.id,
        "node-a"
    );
    assert_eq!(
        decode_sources(&sources)
            .expect("valid sources")
            .data
            .sources
            .len(),
        1
    );
    assert_eq!(
        decode_source_items(source_items)
            .expect("valid source items")
            .data
            .id,
        "rss"
    );
}

#[test]
fn decode_error_display_includes_request_and_failure_kind() {
    let error = decode_batch(response(10, 500, b"error")).unwrap_err();

    assert_eq!(
        error.to_string(),
        "request 10 returned HTTP 500; expected a 2xx response"
    );
}

fn source_items_echo_body() -> &'static [u8] {
    br#"{
        "data": {"id":"rss","status":"success","updatedTime":1780000000000,"items":[]},
        "meta": {"generatedAt":1780000000000,"sourceId":"rss","status":"success","itemCount":0,"unfilteredItemCount":0,"since":1780000000000,"limit":20},
        "errors": []
    }"#
}

fn source_items_echo_value() -> Value {
    serde_json::from_slice(source_items_echo_body()).expect("source-items fixture is valid JSON")
}

fn batch_echo_value() -> Value {
    serde_json::from_slice(valid_batch_body()).expect("batch fixture is valid JSON")
}

fn source_items_request_without_optional_values() -> SourceItemsRequest {
    SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: None,
        limit: None,
        latest: false,
    }
}

fn batch_request_without_optional_values() -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: None,
        latest: false,
    }
}

fn assert_invalid_json(error: DecodeError, request_id: u64) {
    assert!(matches!(
        error,
        DecodeError::InvalidJson {
            request_id: actual,
            ..
        } if actual == RequestId::new(request_id)
    ));
}

#[test]
fn response_decoders_reject_explicit_null_optional_fields() {
    for field in ["since", "limit"] {
        let mut source_items = source_items_echo_value();
        source_items["meta"][field] = Value::Null;
        assert_invalid_json(
            decode_source_items(response(
                13,
                200,
                serde_json::to_vec(&source_items).expect("encode source-items fixture"),
            ))
            .unwrap_err(),
            13,
        );

        let mut batch = batch_echo_value();
        batch["meta"]["filters"][field] = Value::Null;
        assert_invalid_json(
            decode_batch(response(
                14,
                200,
                serde_json::to_vec(&batch).expect("encode batch fixture"),
            ))
            .unwrap_err(),
            14,
        );
    }
}

#[test]
fn response_decoders_accept_missing_optional_fields_as_none() {
    for field in ["since", "limit"] {
        let mut source_items = source_items_echo_value();
        source_items["meta"].as_object_mut().unwrap().remove(field);
        let decoded = decode_source_items(response(
            15,
            200,
            serde_json::to_vec(&source_items).expect("encode source-items fixture"),
        ))
        .expect("missing source-items optional field");
        assert_eq!(decoded.meta.since.is_some(), field != "since");
        assert_eq!(decoded.meta.limit.is_some(), field != "limit");

        let mut batch = batch_echo_value();
        batch["meta"]["filters"]
            .as_object_mut()
            .unwrap()
            .remove(field);
        let decoded = decode_batch(response(
            16,
            200,
            serde_json::to_vec(&batch).expect("encode batch fixture"),
        ))
        .expect("missing batch optional field");
        assert_eq!(decoded.meta.filters.since.is_some(), field != "since");
        assert_eq!(decoded.meta.filters.limit.is_some(), field != "limit");
    }
}

#[test]
fn request_aware_decoders_reject_explicit_null_optional_fields() {
    for field in ["since", "limit"] {
        let mut source_items = source_items_echo_value();
        source_items["meta"][field] = Value::Null;
        assert_invalid_json(
            decode_source_items_for_request(
                response(
                    17,
                    200,
                    serde_json::to_vec(&source_items).expect("encode source-items fixture"),
                ),
                &SourceItemsRequest {
                    expected_source_id: "rss".into(),
                    since: Some(serde_json::json!(1_780_000_000_000_u64)),
                    limit: Some(20),
                    latest: false,
                },
            )
            .unwrap_err(),
            17,
        );

        let mut batch = batch_echo_value();
        batch["meta"]["filters"][field] = Value::Null;
        assert_invalid_json(
            decode_batch_for_request(
                response(
                    18,
                    200,
                    serde_json::to_vec(&batch).expect("encode batch fixture"),
                ),
                &SourceBatchRequest {
                    source_ids: vec!["rss".into()],
                    columns: Vec::new(),
                    types: Vec::new(),
                    since: Some(serde_json::json!(1_780_000_000_000_u64)),
                    limit: Some(20),
                    latest: false,
                },
            )
            .unwrap_err(),
            18,
        );
    }
}

#[test]
fn request_aware_decoders_accept_missing_optional_fields_as_none() {
    let mut source_items = source_items_echo_value();
    source_items["meta"]
        .as_object_mut()
        .unwrap()
        .remove("since");
    source_items["meta"]
        .as_object_mut()
        .unwrap()
        .remove("limit");
    let decoded = decode_source_items_for_request(
        response(
            19,
            200,
            serde_json::to_vec(&source_items).expect("encode source-items fixture"),
        ),
        &source_items_request_without_optional_values(),
    )
    .expect("missing source-items optional fields");
    assert!(decoded.meta.since.is_none());
    assert!(decoded.meta.limit.is_none());

    let mut batch = batch_echo_value();
    batch["meta"]["filters"]
        .as_object_mut()
        .unwrap()
        .remove("since");
    batch["meta"]["filters"]
        .as_object_mut()
        .unwrap()
        .remove("limit");
    let decoded = decode_batch_for_request(
        response(
            20,
            200,
            serde_json::to_vec(&batch).expect("encode batch fixture"),
        ),
        &batch_request_without_optional_values(),
    )
    .expect("missing batch optional fields");
    assert!(decoded.meta.filters.since.is_none());
    assert!(decoded.meta.filters.limit.is_none());
}

#[test]
fn request_aware_source_items_decode_checks_expected_source_and_echo() {
    let response = response(11, 200, source_items_echo_body());
    let request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    assert!(decode_source_items_for_request(response.clone(), &request).is_ok());

    let mut wrong_id = request.clone();
    wrong_id.expected_source_id = "other".into();
    assert!(matches!(
        decode_source_items_for_request(response.clone(), &wrong_id),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(11)
    ));

    let mut wrong_limit = request;
    wrong_limit.limit = Some(30);
    assert!(matches!(
        decode_source_items_for_request(response, &wrong_limit),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(11)
    ));
}

#[test]
fn request_aware_decoders_accept_latestnews_effective_clamped_limits() {
    for (index, (requested, effective)) in [(1, 1), (100, 100), (101, 100), (1000, 100)]
        .into_iter()
        .enumerate()
    {
        let mut source = source_items_echo_value();
        source["meta"]["limit"] = serde_json::json!(effective);
        let source_request = SourceItemsRequest {
            expected_source_id: "rss".into(),
            since: Some(serde_json::json!(1_780_000_000_000_u64)),
            limit: Some(requested),
            latest: false,
        };
        assert!(
            decode_source_items_for_request(
                response(
                    21 + index as u64,
                    200,
                    serde_json::to_vec(&source).expect("encode source-items fixture")
                ),
                &source_request,
            )
            .is_ok()
        );

        let mut batch = batch_echo_value();
        batch["meta"]["filters"]["limit"] = serde_json::json!(effective);
        let batch_request = SourceBatchRequest {
            source_ids: vec!["rss".into()],
            columns: Vec::new(),
            types: Vec::new(),
            since: Some(serde_json::json!(1_780_000_000_000_u64)),
            limit: Some(requested),
            latest: false,
        };
        assert!(
            decode_batch_for_request(
                response(
                    31 + index as u64,
                    200,
                    serde_json::to_vec(&batch).expect("encode batch fixture")
                ),
                &batch_request,
            )
            .is_ok()
        );
    }
}

#[test]
fn source_limit_decoders_reject_zero_and_malformed_values() {
    for (index, (bad, invalid_json)) in [
        (serde_json::json!(0), false),
        (serde_json::json!(-1), true),
        (serde_json::json!(1.5), true),
        (serde_json::json!("bad"), true),
    ]
    .into_iter()
    .enumerate()
    {
        let mut source = source_items_echo_value();
        source["meta"]["limit"] = bad.clone();
        let source_request_id = 41 + index as u64;
        let source_error = decode_source_items(response(
            source_request_id,
            200,
            serde_json::to_vec(&source).expect("encode source-items fixture"),
        ))
        .unwrap_err();
        if invalid_json {
            assert!(matches!(
                source_error,
                DecodeError::InvalidJson { request_id, .. }
                    if request_id == RequestId::new(source_request_id)
            ));
        } else {
            assert!(matches!(
                source_error,
                DecodeError::ContractViolation { request_id, .. }
                    if request_id == RequestId::new(source_request_id)
            ));
        }

        let mut batch = batch_echo_value();
        batch["meta"]["filters"]["limit"] = bad;
        let batch_request_id = 51 + index as u64;
        let batch_error = decode_batch(response(
            batch_request_id,
            200,
            serde_json::to_vec(&batch).expect("encode batch fixture"),
        ))
        .unwrap_err();
        if invalid_json {
            assert!(matches!(
                batch_error,
                DecodeError::InvalidJson { request_id, .. }
                    if request_id == RequestId::new(batch_request_id)
            ));
        } else {
            assert!(matches!(
                batch_error,
                DecodeError::ContractViolation { request_id, .. }
                    if request_id == RequestId::new(batch_request_id)
            ));
        }
    }
}

#[test]
fn request_aware_batch_decode_checks_filter_echo_and_accepts_empty_partial() {
    let body = br#"{
        "data": [],
        "meta": {"generatedAt":1780000000000,"requestedSourceCount":1,"resolvedSourceCount":0,"partial":true,"omittedSourceIds":["rss"],"itemCount":0,"unfilteredItemCount":0,"filters":{"sourceIds":["rss"],"columns":[],"types":[],"since":1780000000000,"limit":20}},
        "errors": []
    }"#;
    let response = response(12, 200, body);
    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    assert!(decode_batch_for_request(response.clone(), &request).is_ok());

    let mut wrong_since = request;
    wrong_since.since = Some(serde_json::json!(1_780_000_000_001_u64));
    assert!(matches!(
        decode_batch_for_request(response, &wrong_since),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(12)
    ));
}

#[test]
fn request_aware_batch_decode_accepts_source_expansion_for_selectors() {
    let mut body = serde_json::json!({
        "data": [
            {
                "id": "source-a",
                "status": "empty",
                "updatedTime": 1780000000000_u64,
                "items": []
            },
            {
                "id": "source-b",
                "status": "empty",
                "updatedTime": 1780000000000_u64,
                "items": []
            }
        ],
        "meta": {
            "generatedAt": 1780000000000_u64,
            "requestedSourceCount": 2,
            "resolvedSourceCount": 2,
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": ["source-a", "source-b"],
                "columns": ["tech"],
                "types": ["realtime"],
                "limit": 20
            }
        },
        "errors": []
    });
    let selector_request = SourceBatchRequest {
        source_ids: vec!["source-a".into()],
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: None,
        limit: Some(20),
        latest: false,
    };
    assert!(
        decode_batch_for_request(
            response(
                26,
                200,
                serde_json::to_vec(&body).expect("encode selector expansion fixture")
            ),
            &selector_request,
        )
        .is_ok()
    );

    body["meta"]["filters"]["columns"] = serde_json::json!([]);
    body["meta"]["filters"]["types"] = serde_json::json!([]);
    let source_only_request = SourceBatchRequest {
        source_ids: vec!["source-a".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    assert!(matches!(
        decode_batch_for_request(
            response(
                27,
                200,
                serde_json::to_vec(&body).expect("encode source scope fixture")
            ),
            &source_only_request,
        ),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(27)
    ));
}

#[test]
fn request_aware_batch_decode_accepts_latest_selector_expansion_with_partial_errors() {
    let mut body = batch_echo_value();
    body["meta"]["requestedSourceCount"] = serde_json::json!(2);
    body["meta"]["resolvedSourceCount"] = serde_json::json!(1);
    body["meta"]["partial"] = Value::Bool(true);
    body["meta"]["omittedSourceIds"] = serde_json::json!(["missing-source"]);
    body["meta"]["filters"]["sourceIds"] = serde_json::json!(["rss", "missing-source"]);
    body["meta"]["filters"]["columns"] = serde_json::json!(["tech"]);
    body["meta"]["filters"]["types"] = serde_json::json!(["realtime"]);
    body["errors"] = serde_json::json!([{
        "code": "SOURCE_UNAVAILABLE",
        "sourceId": "missing-source",
        "message": "source unavailable"
    }]);

    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: true,
    };
    let encoded = serde_json::to_vec(&body).expect("encode latest selector fixture");
    let decoded = decode_batch_for_request(response(28, 200, encoded.clone()), &request)
        .expect("latest selector expansion may return a partial response");
    assert!(decoded.meta.partial);
    assert_eq!(decoded.meta.omitted_source_ids, ["missing-source"]);
    assert_eq!(
        decoded.errors[0].source_id.as_deref(),
        Some("missing-source")
    );

    let mut wrong_echo = request;
    wrong_echo.columns = vec!["other".into()];
    assert!(matches!(
        decode_batch_for_request(response(29, 200, encoded), &wrong_echo),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(29)
    ));
}

#[test]
fn request_aware_batch_decode_accepts_selector_only_latest_partial_errors() {
    let mut body = batch_echo_value();
    body["meta"]["requestedSourceCount"] = serde_json::json!(2);
    body["meta"]["resolvedSourceCount"] = serde_json::json!(1);
    body["meta"]["partial"] = Value::Bool(true);
    body["meta"]["omittedSourceIds"] = serde_json::json!(["missing-source"]);
    body["meta"]["filters"]["sourceIds"] = serde_json::json!(["rss", "missing-source"]);
    body["meta"]["filters"]["columns"] = serde_json::json!(["tech"]);
    body["meta"]["filters"]["types"] = serde_json::json!(["realtime"]);
    body["errors"] = serde_json::json!([{
        "code": "SOURCE_UNAVAILABLE",
        "sourceId": "missing-source",
        "message": "source unavailable"
    }]);

    let request = SourceBatchRequest {
        source_ids: Vec::new(),
        columns: vec!["tech".into()],
        types: vec!["realtime".into()],
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: true,
    };
    let encoded = serde_json::to_vec(&body).expect("encode selector-only latest fixture");
    let decoded = decode_batch_for_request(response(30, 200, encoded.clone()), &request)
        .expect("selector-only latest may return a partial response");
    assert!(decoded.meta.partial);
    assert_eq!(decoded.meta.omitted_source_ids, ["missing-source"]);
    assert_eq!(
        decoded.errors[0].source_id.as_deref(),
        Some("missing-source")
    );

    let mut wrong_echo = request;
    wrong_echo.types = vec!["normal".into()];
    assert!(matches!(
        decode_batch_for_request(response(31, 200, encoded), &wrong_echo),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(31)
    ));
}

#[test]
fn request_aware_batch_decode_preserves_generic_partial_error_without_source() {
    let mut body = batch_echo_value();
    body["meta"]["partial"] = Value::Bool(true);
    body["errors"] = serde_json::json!([{
        "code": "UPSTREAM_UNAVAILABLE",
        "message": "remote service unavailable"
    }]);

    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: true,
    };
    let encoded = serde_json::to_vec(&body).expect("encode generic partial fixture");
    let decoded = decode_batch_for_request(response(32, 200, encoded.clone()), &request)
        .expect("generic partial diagnostics may omit source id");
    assert!(decoded.meta.partial);
    assert_eq!(decoded.errors[0].source_id, None);
    assert_eq!(decoded.errors[0].message, "remote service unavailable");

    let mut wrong_echo = request;
    wrong_echo.limit = Some(30);
    assert!(matches!(
        decode_batch_for_request(response(33, 200, encoded), &wrong_echo),
        Err(DecodeError::ContractViolation { request_id, .. })
            if request_id == RequestId::new(33)
    ));
}

#[test]
fn request_aware_batch_decode_rejects_unrelated_source_error() {
    let mut body = batch_echo_value();
    body["meta"]["partial"] = Value::Bool(true);
    body["errors"] = serde_json::json!([{
        "code": "SOURCE_ERROR",
        "sourceId": "unrelated-source",
        "message": "unrelated source failed"
    }]);

    let request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    let error = decode_batch_for_request(
        response(
            34,
            200,
            serde_json::to_vec(&body).expect("encode unrelated source error fixture"),
        ),
        &request,
    )
    .expect_err("unrelated source errors must fail closed");
    assert!(matches!(
        error,
        DecodeError::ContractViolation { request_id, .. }
            if request_id == RequestId::new(34)
    ));
}

#[test]
fn request_aware_decoders_preserve_unknown_error_code_diagnostics() {
    let unknown_code = "FUTURE_SOURCE_ERROR";

    let mut source_items = source_items_echo_value();
    source_items["errors"] = serde_json::json!([{
        "code": unknown_code,
        "sourceId": "rss",
        "message": "future diagnostic"
    }]);
    let source_request = SourceItemsRequest {
        expected_source_id: "rss".into(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    let decoded_source = decode_source_items_for_request(
        response(
            24,
            200,
            serde_json::to_vec(&source_items).expect("encode source-items fixture"),
        ),
        &source_request,
    )
    .expect("unknown source error code remains an opaque diagnostic");
    assert_eq!(decoded_source.errors[0].code.as_deref(), Some(unknown_code));

    let mut batch = batch_echo_value();
    batch["meta"]["partial"] = Value::Bool(true);
    batch["errors"] = serde_json::json!([{
        "code": unknown_code,
        "sourceId": "rss",
        "message": "future diagnostic"
    }]);
    let batch_request = SourceBatchRequest {
        source_ids: vec!["rss".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: Some(serde_json::json!(1_780_000_000_000_u64)),
        limit: Some(20),
        latest: false,
    };
    let decoded_batch = decode_batch_for_request(
        response(
            25,
            200,
            serde_json::to_vec(&batch).expect("encode batch fixture"),
        ),
        &batch_request,
    )
    .expect("unknown batch error code remains an opaque diagnostic");
    assert_eq!(decoded_batch.errors[0].code.as_deref(), Some(unknown_code));
}

#[test]
fn selector_cartesian_echo_matrix_is_deterministic() {
    let columns = [
        "china", "finance", "hottest", "tech", "life", "video", "other",
    ];
    let types = ["hottest", "normal", "realtime"];

    for (index, (column, source_type)) in columns
        .iter()
        .flat_map(|column| types.iter().map(move |source_type| (*column, *source_type)))
        .enumerate()
    {
        let request_id = 100 + index as u64 * 2;
        let mut body = batch_echo_value();
        body["data"][0]["id"] = serde_json::json!("source-a");
        body["meta"]["requestedSourceCount"] = serde_json::json!(1);
        body["meta"]["resolvedSourceCount"] = serde_json::json!(1);
        body["meta"]["partial"] = Value::Bool(true);
        body["meta"]["filters"]["sourceIds"] = serde_json::json!(["source-a"]);
        body["meta"]["filters"]["columns"] = serde_json::json!([column]);
        body["meta"]["filters"]["types"] = serde_json::json!([source_type]);
        body["errors"] = serde_json::json!([{
            "code": "UPSTREAM_UNAVAILABLE",
            "message": "remote service unavailable"
        }]);

        let request = SourceBatchRequest {
            source_ids: Vec::new(),
            columns: vec![column.into()],
            types: vec![source_type.into()],
            since: Some(serde_json::json!(1_780_000_000_000_u64)),
            limit: Some(20),
            latest: true,
        };
        let encoded = serde_json::to_vec(&body).expect("encode selector matrix fixture");
        assert!(
            decode_batch_for_request(response(request_id, 200, encoded), &request).is_ok(),
            "selector echo should decode for column={column}, type={source_type}"
        );

        body["meta"]["filters"]["types"] = serde_json::json!(["wrong"]);
        let error = decode_batch_for_request(
            response(
                request_id + 1,
                200,
                serde_json::to_vec(&body).expect("encode mismatched selector fixture"),
            ),
            &request,
        )
        .expect_err("mismatched type echo must fail");
        assert!(matches!(
            error,
            DecodeError::ContractViolation { request_id: actual, .. }
                if actual == RequestId::new(request_id + 1)
        ));
    }
}
