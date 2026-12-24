use serde_json::json;
use siftivra_api::{
    FIXTURE_BASE_URL, FixtureResponse, FixtureTransport, HttpMethod, HttpTransport, RequestId,
    SourceBatchRequest, SourceItemsRequest, build_source_batch_request, build_source_items_request,
    decode_batch_for_request, decode_source_items_for_request,
};

const LATESTNEWS_REDIRECTS: &[(&str, &str, bool)] = &[
    ("v2ex", "v2ex-share", true),
    ("wallstreetcn", "wallstreetcn-quick", true),
    ("36kr", "36kr-quick", true),
    ("pcbeta", "pcbeta-windows11", true),
    ("cls", "cls-telegraph", true),
    ("xueqiu", "xueqiu-hotstock", true),
    ("fastbull", "fastbull-express", true),
    ("github", "github-trending-today", true),
    ("bilibili", "bilibili-hot-search", true),
    ("chongbuluo", "chongbuluo-latest", true),
    ("tencent", "tencent-hot", true),
    ("qqvideo", "qqvideo-cartoon", false),
    ("iqiyi", "iqiyi-hot-ranklist", true),
    ("youku", "youku-webcomic-today", true),
    ("amz123", "amz123-kx", true),
    ("epic", "epic-free-game", true),
];

#[test]
fn source_items_accepts_each_fetchable_latestnews_redirect() {
    for (index, (alias, canonical_id, _)) in LATESTNEWS_REDIRECTS.iter().enumerate() {
        let request_id = RequestId::new(index as u64 + 101);
        let request_context = SourceItemsRequest {
            expected_source_id: (*alias).to_owned(),
            since: None,
            limit: Some(20),
            latest: false,
        };
        let request = build_source_items_request(request_id, FIXTURE_BASE_URL, &request_context)
            .expect("source alias path is a valid request");
        let body = source_items_body(canonical_id);
        let mut transport = FixtureTransport::new().route(
            HttpMethod::Get,
            request.url.clone(),
            FixtureResponse::ok(body),
        );
        let response = transport.send(request).expect("alias route responds");
        let decoded =
            decode_source_items_for_request(response, &request_context).unwrap_or_else(|error| {
                panic!("{alias} → {canonical_id} is a valid redirect: {error:?}")
            });

        assert_eq!(decoded.data.id, *canonical_id);
        assert_eq!(decoded.meta.source_id, *canonical_id);
    }
}

#[test]
fn source_batch_canonicalizes_redirects_and_deduplicates_alias_pairs() {
    for (index, (alias, canonical_id, batch_selectable)) in LATESTNEWS_REDIRECTS.iter().enumerate()
    {
        if !batch_selectable {
            continue;
        }
        for source_ids in [
            vec![(*alias).to_owned()],
            vec![(*alias).to_owned(), (*canonical_id).to_owned()],
        ] {
            let request_id = RequestId::new(index as u64 + 201);
            let request_context = SourceBatchRequest {
                source_ids,
                columns: Vec::new(),
                types: Vec::new(),
                since: None,
                limit: Some(20),
                latest: false,
            };
            let request =
                build_source_batch_request(request_id, FIXTURE_BASE_URL, &request_context)
                    .expect("source aliases are valid explicit selectors");
            let body = batch_body(canonical_id);
            let mut transport = FixtureTransport::new().route(
                HttpMethod::Post,
                request.url.clone(),
                FixtureResponse::ok(body),
            );
            let response = transport.send(request).expect("batch route responds");
            let decoded =
                decode_batch_for_request(response, &request_context).unwrap_or_else(|error| {
                    panic!(
                        "{} resolves to {canonical_id}: {error:?}",
                        request_context.source_ids.join(", ")
                    )
                });

            assert_eq!(decoded.meta.requested_source_count, 1);
            assert_eq!(decoded.meta.filters.source_ids, [*canonical_id]);
            assert_eq!(decoded.data[0].id, *canonical_id);
        }
    }
}

#[test]
fn source_redirect_validation_still_rejects_an_unrelated_returned_id() {
    let request = SourceBatchRequest {
        source_ids: vec!["v2ex".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let response = batch_body("unrelated-source");
    let built = build_source_batch_request(RequestId::new(301), FIXTURE_BASE_URL, &request)
        .expect("source request builds");
    let mut transport = FixtureTransport::new().route(
        HttpMethod::Post,
        built.url.clone(),
        FixtureResponse::ok(response),
    );
    let response = transport.send(built).expect("batch route responds");

    assert!(decode_batch_for_request(response, &request).is_err());
}

#[test]
fn source_redirect_validation_rejects_an_unsolicited_alias_diagnostic() {
    let request = SourceBatchRequest {
        source_ids: vec!["v2ex-share".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let body = serde_json::to_vec(&json!({
        "data": [],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 0,
            "partial": true,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {"sourceIds": [], "columns": [], "types": [], "limit": 20}
        },
        "errors": [{"sourceId": "v2ex", "message": "unrequested source alias failed"}]
    }))
    .expect("unsolicited source error fixture JSON");
    let built = build_source_batch_request(RequestId::new(303), FIXTURE_BASE_URL, &request)
        .expect("source request builds");
    let mut transport = FixtureTransport::new().route(
        HttpMethod::Post,
        built.url.clone(),
        FixtureResponse::ok(body),
    );
    let response = transport.send(built).expect("batch route responds");

    assert!(decode_batch_for_request(response, &request).is_err());
}

#[test]
fn source_batch_keeps_the_disabled_qqvideo_redirect_as_a_diagnostic() {
    let request = SourceBatchRequest {
        source_ids: vec!["qqvideo".into()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let body = serde_json::to_vec(&json!({
        "data": [],
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "requestedSourceCount": 1,
            "resolvedSourceCount": 0,
            "partial": true,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {"sourceIds": [], "columns": [], "types": [], "limit": 20}
        },
        "errors": [{"sourceId": "qqvideo", "message": "Invalid source id"}]
    }))
    .expect("disabled redirect response JSON");
    let built = build_source_batch_request(RequestId::new(302), FIXTURE_BASE_URL, &request)
        .expect("source request builds");
    let mut transport = FixtureTransport::new().route(
        HttpMethod::Post,
        built.url.clone(),
        FixtureResponse::ok(body),
    );
    let response = transport.send(built).expect("batch route responds");
    let decoded = decode_batch_for_request(response, &request)
        .expect("batch keeps the disabled alias as a diagnostic");

    assert_eq!(decoded.meta.requested_source_count, 1);
    assert!(decoded.data.is_empty());
    assert_eq!(decoded.errors[0].source_id.as_deref(), Some("qqvideo"));
}

fn source_items_body(source_id: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": {
            "id": source_id,
            "status": "empty",
            "updatedTime": 1_780_000_000_000_u64,
            "items": []
        },
        "meta": {
            "generatedAt": 1_780_000_000_000_u64,
            "sourceId": source_id,
            "status": "empty",
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "limit": 20
        },
        "errors": []
    }))
    .expect("source-items fixture JSON")
}

fn batch_body(source_id: &str) -> Vec<u8> {
    serde_json::to_vec(&json!({
        "data": [{
            "id": source_id,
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
                "sourceIds": [source_id],
                "columns": [],
                "types": [],
                "limit": 20
            }
        },
        "errors": []
    }))
    .expect("batch fixture JSON")
}
