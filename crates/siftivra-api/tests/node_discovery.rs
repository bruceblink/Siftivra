use std::collections::BTreeMap;

use serde_json::{Value, json};
use siftivra_api::{
    FixtureTransport, HttpMethod, HttpRequest, HttpResponse, HttpTransport, NODE_PATH,
    NodeDiscoveryError, RedirectFreeTransport, RemoteNodeIdentity, RequestId, TransportError,
    build_node_request, discover_node,
};

fn manifest(id: &str) -> Value {
    json!({
        "data": {
            "node": {"id": id, "name": "LatestNews", "version": "1.0.0"},
            "apiBasePath": "/api",
            "endpoints": {
                "node": NODE_PATH,
                "sources": "/api/v1/sources",
                "sourceBatch": "/api/v1/sources/batch",
                "articleSearch": "/api/v1/articles/search",
                "articleEvent": "/api/v1/events/{eventId}"
            },
            "connections": {"upstreamEndpoint": "https://unrelated.example"},
            "sources": [], "columns": []
        },
        "meta": {"generatedAt": 1780000000000_u64}, "errors": []
    })
}

#[derive(Default)]
struct RecordingTransport {
    requests: Vec<HttpRequest>,
    body: Vec<u8>,
    status: u16,
}

impl HttpTransport for RecordingTransport {
    fn send(&mut self, _request: HttpRequest) -> Result<HttpResponse, TransportError> {
        panic!("node discovery must explicitly prohibit redirects")
    }
}

impl RedirectFreeTransport for RecordingTransport {
    fn send_without_redirects(
        &mut self,
        request: HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        let request_id = request.request_id;
        self.requests.push(request);
        Ok(HttpResponse {
            request_id,
            status: self.status,
            headers: BTreeMap::new(),
            body: self.body.clone(),
        })
    }
}

#[test]
fn discovery_uses_only_the_fixed_node_path() {
    let mut transport = RecordingTransport {
        body: serde_json::to_vec(&manifest("node-a")).unwrap(),
        status: 200,
        ..Default::default()
    };
    let identity =
        discover_node(RequestId::new(1), "https://news.example/", &mut transport).unwrap();
    assert_eq!(identity.identity().node_id(), "node-a");
    assert!(identity.supports_events());
    assert_eq!(transport.requests.len(), 1);
    assert_eq!(transport.requests[0].method, HttpMethod::Get);
    assert_eq!(
        transport.requests[0].url,
        "https://news.example/api/v1/node"
    );
    assert!(transport.requests[0].body.is_empty());
}

#[test]
fn discovery_rejects_invalid_manifests_without_following_advertised_urls() {
    for (pointer, replacement) in [
        ("/data/node/id", json!(" node-a ")),
        ("/data/apiBasePath", json!("https://other.example/api")),
        (
            "/data/endpoints/sourceBatch",
            json!("https://other.example/batch"),
        ),
        ("/data/endpoints/articleSearch", json!("/wrong")),
        (
            "/data/endpoints/articleEvent",
            json!("https://other.example/events"),
        ),
        ("/errors", json!([{"message": "unavailable"}])),
    ] {
        let mut body = manifest("node-a");
        *body.pointer_mut(pointer).unwrap() = replacement;
        let mut transport = RecordingTransport {
            body: serde_json::to_vec(&body).unwrap(),
            status: 200,
            ..Default::default()
        };
        assert!(
            discover_node(RequestId::new(1), "https://news.example", &mut transport).is_err(),
            "{pointer}"
        );
        assert_eq!(transport.requests.len(), 1);
    }
    let mut transport = RecordingTransport {
        body: serde_json::to_vec(&manifest("node-a")).unwrap(),
        status: 503,
        ..Default::default()
    };
    assert!(discover_node(RequestId::new(1), "https://news.example", &mut transport).is_err());
}

#[test]
fn optional_event_endpoint_can_be_absent_and_redirects_are_rejected() {
    let mut body = manifest("node-a");
    body["data"]["endpoints"]
        .as_object_mut()
        .unwrap()
        .remove("articleEvent");
    let mut transport = RecordingTransport {
        body: serde_json::to_vec(&body).unwrap(),
        status: 200,
        ..Default::default()
    };
    let discovered =
        discover_node(RequestId::new(1), "https://news.example", &mut transport).unwrap();
    assert!(!discovered.supports_events());
    transport.status = 302;
    assert!(discover_node(RequestId::new(1), "https://news.example", &mut transport).is_err());
    assert_eq!(transport.requests.len(), 2);
}

#[test]
fn identity_includes_normalized_endpoint_and_reported_node() {
    let a = RemoteNodeIdentity::new("https://NEWS.example:443/", "node-a").unwrap();
    let same = RemoteNodeIdentity::new("https://news.example", "node-a").unwrap();
    let other_node = RemoteNodeIdentity::new("https://news.example", "node-b").unwrap();
    let other_endpoint = RemoteNodeIdentity::new("https://other.example", "node-a").unwrap();
    let prefixed = RemoteNodeIdentity::new("https://news.example/brc/", "node-a").unwrap();
    let other_prefix = RemoteNodeIdentity::new("https://news.example/stale", "node-a").unwrap();
    assert_eq!(a.scope_key(), same.scope_key());
    assert_ne!(a.scope_key(), other_node.scope_key());
    assert_ne!(a.scope_key(), other_endpoint.scope_key());
    assert_ne!(a.scope_key(), prefixed.scope_key());
    assert_ne!(prefixed.scope_key(), other_prefix.scope_key());
    assert_eq!(
        build_node_request(RequestId::new(1), prefixed.endpoint())
            .unwrap()
            .url,
        "https://news.example/brc/api/v1/node"
    );
    assert!(a.scope_key().len() <= 100);
    assert!(!a.scope_key().contains("news.example"));
    for id in ["", " node-a", "node a", "node\na"] {
        assert!(RemoteNodeIdentity::new("https://news.example", id).is_err());
    }
    assert!(RemoteNodeIdentity::new("https://news.example", &"x".repeat(161)).is_err());
}

#[test]
fn invalid_request_is_rejected_before_transport() {
    for base in [
        "file:///tmp/node",
        "https://user@news.example",
        "https://@news.example",
        "https:///news.example",
        "https:news.example",
        "https://news.example?q=1",
    ] {
        assert!(matches!(
            build_node_request(RequestId::new(1), base),
            Err(NodeDiscoveryError::InvalidBaseUrl)
        ));
    }
    assert!(matches!(
        build_node_request(RequestId::new(0), "https://news.example"),
        Err(NodeDiscoveryError::InvalidRequestId)
    ));
    let mut fixture = FixtureTransport::new();
    assert!(discover_node(RequestId::new(1), "https://news.example", &mut fixture).is_err());
}
