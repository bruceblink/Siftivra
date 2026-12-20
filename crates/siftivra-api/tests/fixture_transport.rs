use siftivra_api::{
    FIXTURE_BASE_URL, FixtureTransport, HttpMethod, HttpRequest, HttpTransport, RequestError,
    RequestId, ResponseError, TransportError,
};

#[test]
fn latestnews_routes_return_payload_and_propagate_request_id() {
    let mut transport = FixtureTransport::new()
        .node(br#"{"node":"ok"}"#)
        .sources(br#"{"sources":[]}"#)
        .items("rss", br#"{"items":[]}"#)
        .batch(br#"{"data":{"items":[]}}"#);

    let node_id = RequestId::new(1);
    let node = transport
        .send(HttpRequest::get(node_id, transport.node_url()))
        .unwrap();
    assert_eq!(node.request_id, node_id);
    assert_eq!(node.status, 200);
    assert_eq!(node.body, br#"{"node":"ok"}"#);

    let sources_id = RequestId::new(2);
    let sources = transport
        .execute(HttpRequest::get(sources_id, transport.sources_url()))
        .unwrap();
    assert_eq!(sources.request_id, sources_id);
    assert_eq!(sources.body, br#"{"sources":[]}"#);

    let items_id = RequestId::new(3);
    let items = transport
        .send(HttpRequest::get(items_id, transport.items_url("rss")))
        .unwrap();
    assert_eq!(items.request_id, items_id);

    let batch_id = RequestId::new(4);
    let batch = transport
        .send(HttpRequest::post(batch_id, transport.batch_url(), b"{}"))
        .unwrap();
    assert_eq!(batch.request_id, batch_id);
}

#[test]
fn unknown_url_is_a_response_error_with_request_identity() {
    let mut transport = FixtureTransport::new();
    let request_id = RequestId::new(7);
    let error = transport
        .send(HttpRequest::get(
            request_id,
            "https://fixture.test/api/v1/missing",
        ))
        .unwrap_err();
    assert_eq!(
        error,
        TransportError::Response(ResponseError::UnknownUrl {
            request_id,
            method: HttpMethod::Get,
            url: "https://fixture.test/api/v1/missing".into(),
        })
    );
}

#[test]
fn cancelled_and_fenced_requests_cannot_consume_a_fixture() {
    let mut transport = FixtureTransport::new().node(b"ok");
    let cancelled = RequestId::new(8);
    transport.cancel(cancelled);
    assert_eq!(
        transport.send(HttpRequest::get(cancelled, transport.node_url())),
        Err(TransportError::Response(ResponseError::Cancelled {
            request_id: cancelled,
        }))
    );

    let fenced = RequestId::new(9);
    transport.fence(fenced);
    assert_eq!(
        transport.send(HttpRequest::get(fenced, transport.node_url())),
        Err(TransportError::Response(ResponseError::Fenced {
            request_id: fenced,
        }))
    );
}

#[test]
fn response_body_limit_rejects_oversized_fixture_before_delivery() {
    let mut transport = FixtureTransport::new()
        .with_response_body_limit(3)
        .unwrap()
        .node(b"four");
    let request_id = RequestId::new(10);
    assert_eq!(
        transport.send(HttpRequest::get(request_id, transport.node_url())),
        Err(TransportError::Response(ResponseError::BodyTooLarge {
            request_id,
            limit: 3,
            actual: 4,
        }))
    );
    transport.set_response_body_limit(4).unwrap();

    let accepted = transport
        .send(HttpRequest::get(RequestId::new(11), transport.node_url()).with_max_response_bytes(4))
        .unwrap();
    assert_eq!(accepted.body, b"four");
}

#[test]
fn malformed_request_is_rejected_before_route_lookup() {
    let mut transport = FixtureTransport::new();
    assert_eq!(
        transport.send(HttpRequest::get(RequestId::new(12), "javascript:alert(1)")),
        Err(TransportError::Request(RequestError::InvalidUrl {
            url: "javascript:alert(1)".into(),
        }))
    );
    assert_eq!(
        transport.send(HttpRequest::get(RequestId::new(0), FIXTURE_BASE_URL)),
        Err(TransportError::Request(RequestError::InvalidRequestId {
            request_id: RequestId::new(0),
        }))
    );
}
