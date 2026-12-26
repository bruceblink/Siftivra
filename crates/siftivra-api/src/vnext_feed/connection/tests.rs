use serde_json::{Value, json};
use siftivra_core::vnext::feed::{FeedApplication, FeedApply};

use super::*;
use crate::vnext_feed::test_support::{endpoint, transport};
use crate::{FixtureResponse, FixtureTransport, HttpResponse, HttpTransport, TransportError};

mod deadline;

struct Observed {
    inner: FixtureTransport,
    calls: Vec<RequestId>,
    corrupt: Option<(usize, bool)>,
    fail_at: Option<usize>,
}

impl Observed {
    fn new(node: &str) -> Self {
        Self {
            inner: transport(node),
            calls: Vec::new(),
            corrupt: None,
            fail_at: None,
        }
    }
}

impl HttpTransport for Observed {
    fn send(&mut self, request: crate::HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl RedirectFreeTransport for Observed {
    fn send_without_redirects(
        &mut self,
        request: crate::HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        self.calls.push(request.request_id);
        if self.fail_at == Some(self.calls.len()) {
            return Err(crate::ResponseError::Network {
                request_id: request.request_id,
                kind: crate::NetworkErrorKind::Connection,
            }
            .into());
        }
        let mut response = self.inner.send_without_redirects(request)?;
        if let Some((index, redirect)) = self.corrupt
            && self.calls.len() == index
        {
            if redirect {
                response.status = 302;
            } else {
                response.request_id = RequestId::new(999);
            }
        }
        Ok(response)
    }
}

/// Returns an empty valid response for each requested source, with an
/// optional mismatched response ID for a later batch.
#[derive(Default)]
struct BatchProbe {
    requests: Vec<crate::HttpRequest>,
    corrupt_batch: Option<usize>,
}

impl HttpTransport for BatchProbe {
    fn send(&mut self, request: crate::HttpRequest) -> Result<HttpResponse, TransportError> {
        self.send_without_redirects(request)
    }
}

impl RedirectFreeTransport for BatchProbe {
    fn send_without_redirects(
        &mut self,
        request: crate::HttpRequest,
    ) -> Result<HttpResponse, TransportError> {
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        let sources = payload["sources"].as_array().unwrap();
        let data: Vec<_> = sources
            .iter()
            .map(|id| json!({"id": id, "status": "empty", "updatedTime": 1_797_000_000_000_u64, "items": []}))
            .collect();
        let body = json!({
            "data": data,
            "meta": {"generatedAt": 1_797_000_000_000_u64,
                "requestedSourceCount": sources.len(), "resolvedSourceCount": sources.len(),
                "partial": false, "omittedSourceIds": [], "itemCount": 0, "unfilteredItemCount": 0,
                "filters": {"sourceIds": sources, "columns": [], "types": [],
                    "since": payload["since"], "limit": payload["limit"]}},
            "errors": []
        });
        self.requests.push(request.clone());
        Ok(HttpResponse {
            request_id: if self.corrupt_batch == Some(self.requests.len()) {
                RequestId::new(999_999)
            } else {
                request.request_id
            },
            status: 200,
            headers: Default::default(),
            body: serde_json::to_vec(&body).unwrap(),
        })
    }
}

fn connection_with_sources(count: usize) -> FeedConnection {
    let mut connection = connect(&mut Observed::new("node-a"), "account", "profile").unwrap();
    connection.sources = (0..count)
        .map(|index| {
            let id = format!("source-{index:03}");
            (
                id.clone(),
                FeedSource {
                    name: id.clone(),
                    id,
                    enabled: true,
                    redirect: false,
                },
            )
        })
        .collect();
    connection
}

#[test]
fn batch_id_overflow_is_rejected_before_io_and_later_ids_are_checked() {
    use siftivra_core::vnext::feed::SourceFailureReason;

    let connection = connection_with_sources(201);
    let query = connection
        .query(
            connection.sources.keys().cloned(),
            Some(1_797_000_000_000),
            20,
        )
        .unwrap();
    let mut app = FeedApplication::default();
    let ticket = app.start(query).unwrap();
    let mut probe = BatchProbe::default();
    assert_eq!(
        connection.fetch(&mut probe, &ticket, RequestId::new(u64::MAX - 1)),
        Err(FeedFailure::InvalidResponse.into())
    );
    assert!(probe.requests.is_empty());

    probe.corrupt_batch = Some(2);
    let problem = connection
        .fetch(&mut probe, &ticket, RequestId::new(200))
        .unwrap_err();
    assert_eq!(problem.failure, FeedFailure::InvalidResponse);
    assert_eq!(probe.requests.len(), 2);
    assert_eq!(probe.requests[0].request_id, RequestId::new(200));
    assert_eq!(probe.requests[1].request_id, RequestId::new(201));
    assert_eq!(problem.sources.len(), 101);
    assert_eq!(problem.sources[0].source_id, "source-100");
    assert_eq!(problem.sources[0].reason, SourceFailureReason::Unverified);
    assert_eq!(problem.sources[100].source_id, "source-200");
    assert_eq!(
        problem.sources[100].reason,
        SourceFailureReason::NotRequested
    );
    assert!(problem.sources.iter().all(|source| !source.omitted));
}

#[test]
fn maximum_source_query_uses_six_bounded_wire_requests() {
    let connection = connection_with_sources(MAX_FEED_QUERY_SOURCES);
    let since = 1_797_000_000_000;
    let query = connection
        .query(connection.sources.keys().cloned(), Some(since), 20)
        .unwrap();
    assert_eq!(
        connection.query(
            (0..=MAX_FEED_QUERY_SOURCES).map(|i| format!("source-{i:03}")),
            None,
            20
        ),
        Err(ConnectionError::InvalidQuery)
    );
    let mut app = FeedApplication::default();
    let ticket = app.start(query).unwrap();
    let mut probe = BatchProbe::default();
    let result = connection.fetch(&mut probe, &ticket, RequestId::new(200));
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    assert!(app.articles().is_empty());
    assert_eq!(probe.requests.len(), super::super::MAX_FEED_WIRE_REQUESTS);
    let mut requested = Vec::new();
    for (index, request) in probe.requests.iter().enumerate() {
        assert_eq!(request.request_id, RequestId::new(200 + index as u64));
        let payload: Value = serde_json::from_slice(&request.body).unwrap();
        let sources = payload["sources"].as_array().unwrap();
        assert_eq!(sources.len(), if index == 5 { 12 } else { 100 });
        assert_eq!(payload["since"], json!(since));
        assert_eq!(payload["limit"], 20);
        requested.extend(
            sources
                .iter()
                .map(|source| source.as_str().unwrap().to_owned()),
        );
    }
    assert_eq!(
        requested,
        connection.sources.keys().cloned().collect::<Vec<_>>()
    );
}

fn connect(
    transport: &mut Observed,
    account: &str,
    profile: &str,
) -> Result<FeedConnection, ConnectionError> {
    FeedConnection::connect(
        transport,
        endpoint(),
        account,
        profile,
        RequestId::new(101),
        RequestId::new(102),
    )
}

#[test]
fn connection_requires_explicit_enabled_sources_and_distinct_wire_ids() {
    let mut transport = Observed::new("node-a");
    let connection = connect(&mut transport, "account", "profile").unwrap();
    assert_eq!(transport.calls, [RequestId::new(101), RequestId::new(102)]);
    assert_eq!(connection.sources().count(), 2);
    assert!(!connection.sources().find(|s| s.id == "b").unwrap().enabled);
    assert_eq!(
        connection.query(["b".into()], None, 20),
        Err(ConnectionError::DisabledSource)
    );
    assert_eq!(
        connection.query(["missing".into()], None, 20),
        Err(ConnectionError::UnknownSource)
    );
    assert_eq!(
        connection.query([], None, 20),
        Err(ConnectionError::InvalidQuery)
    );
    let query = connection.query(["a".into()], None, 20).unwrap();
    let mut app = FeedApplication::default();
    let ticket = app.start(query).unwrap();
    let result = connection.fetch(&mut transport, &ticket, RequestId::new(103));
    assert_eq!(app.apply(&ticket, result), FeedApply::Applied);
    assert_eq!(app.articles().len(), 1);
    assert_eq!(transport.calls.len(), 3);
}

#[test]
fn invalid_local_inputs_and_cross_scope_tickets_do_not_send() {
    let mut transport = Observed::new("node-a");
    for endpoint in [
        "http://example.test",
        "https://user:secret@example.test",
        "not a URL",
    ] {
        assert!(
            FeedConnection::connect(
                &mut transport,
                endpoint,
                "account",
                "profile",
                RequestId::new(1),
                RequestId::new(2)
            )
            .is_err()
        );
    }
    assert!(
        FeedConnection::connect(
            &mut transport,
            endpoint(),
            "",
            "profile",
            RequestId::new(1),
            RequestId::new(2)
        )
        .is_err()
    );
    assert!(
        FeedConnection::connect(
            &mut transport,
            endpoint(),
            "account",
            "profile",
            RequestId::new(1),
            RequestId::new(1)
        )
        .is_err()
    );
    assert!(transport.calls.is_empty());
    assert!(allowed_endpoint("http://127.0.0.1:9000"));
    assert!(allowed_endpoint("http://[::1]:9000"));
    assert!(allowed_endpoint("http://localhost:9000"));
    let first = connect(&mut transport, "account", "profile").unwrap();
    let mut different_node = Observed::new("node-b");
    let second = connect(&mut different_node, "account", "profile").unwrap();
    let different_account = connect(&mut transport, "other", "profile").unwrap();
    let different_profile = connect(&mut transport, "account", "other").unwrap();
    let mut app = FeedApplication::default();
    let ticket = app
        .start(first.query(["a".into()], None, 20).unwrap())
        .unwrap();
    let before = transport.calls.len();
    for connection in [&second, &different_account, &different_profile] {
        assert_eq!(
            connection
                .fetch(&mut transport, &ticket, RequestId::new(200))
                .unwrap_err()
                .failure,
            FeedFailure::InvalidResponse
        );
    }
    assert_eq!(transport.calls.len(), before);
}

#[test]
fn redirects_and_mismatched_response_ids_are_rejected() {
    for (index, redirect) in [
        (1, true),
        (2, true),
        (1, false),
        (2, false),
        (3, true),
        (3, false),
    ] {
        let mut transport = Observed::new("node-a");
        transport.corrupt = Some((index, redirect));
        let connection = connect(&mut transport, "account", "profile");
        if index <= 2 {
            assert!(connection.is_err());
            assert_eq!(transport.calls.len(), index);
        } else {
            let connection = connection.unwrap();
            let mut app = FeedApplication::default();
            let ticket = app
                .start(connection.query(["a".into()], None, 20).unwrap())
                .unwrap();
            assert!(
                connection
                    .fetch(&mut transport, &ticket, RequestId::new(103))
                    .is_err()
            );
        }
    }
}

#[test]
fn catalog_redirects_cannot_override_disabled_canonical_sources() {
    for reverse in [false, true] {
        let mut transport = Observed::new("node-a");
        let url = transport.inner.sources_url();
        let response = transport
            .inner
            .send_without_redirects(crate::HttpRequest::get(RequestId::new(10), &url))
            .unwrap();
        let mut catalog: Value = serde_json::from_slice(&response.body).unwrap();
        let template = catalog["data"]["sources"][0].clone();
        let mut canonical = template.clone();
        canonical["id"] = json!("github-trending-today");
        canonical["disabled"] = json!(true);
        let mut alias = template;
        alias["id"] = json!("github");
        alias["redirectTo"] = json!("github-trending-today");
        catalog["data"]["sources"] = if reverse {
            json!([canonical, alias])
        } else {
            json!([alias, canonical])
        };
        catalog["meta"]["disabledCount"] = json!(1);
        catalog["meta"]["redirectCount"] = json!(1);
        transport.inner.insert_route(
            crate::HttpMethod::Get,
            &url,
            FixtureResponse::ok(serde_json::to_vec(&catalog).unwrap()),
        );
        let connection = connect(&mut transport, "account", "profile").unwrap();
        assert_eq!(
            connection.query(["github".into()], None, 20),
            Err(ConnectionError::DisabledSource)
        );
        assert_eq!(
            connection.query(["github-trending-today".into()], None, 20),
            Err(ConnectionError::DisabledSource)
        );
        catalog["data"]["sources"][if reverse { 1 } else { 0 }]["redirectTo"] = json!("missing");
        transport.inner.insert_route(
            crate::HttpMethod::Get,
            &url,
            FixtureResponse::ok(serde_json::to_vec(&catalog).unwrap()),
        );
        assert!(matches!(
            connect(&mut transport, "account", "profile"),
            Err(ConnectionError::Catalog)
        ));
    }
}

#[test]
fn aliases_require_an_enabled_catalog_entry_and_enabled_target() {
    let mut transport = Observed::new("node-a");
    let url = transport.inner.sources_url();
    let response = transport
        .inner
        .send_without_redirects(crate::HttpRequest::get(RequestId::new(10), &url))
        .unwrap();
    let mut catalog: Value = serde_json::from_slice(&response.body).unwrap();
    catalog["data"]["sources"][0]["id"] = json!("github-trending-today");
    transport.inner.insert_route(
        crate::HttpMethod::Get,
        &url,
        FixtureResponse::ok(serde_json::to_vec(&catalog).unwrap()),
    );
    let connection = connect(&mut transport, "account", "profile").unwrap();
    assert_eq!(
        connection.query(["github".into()], None, 20),
        Err(ConnectionError::UnknownSource)
    );
    let mut alias = catalog["data"]["sources"][0].clone();
    alias["id"] = json!("github");
    alias["redirectTo"] = json!("github-trending-today");
    alias["disabled"] = json!(true);
    catalog["data"]["sources"]
        .as_array_mut()
        .unwrap()
        .push(alias);
    catalog["meta"]["sourceCount"] = json!(3);
    catalog["meta"]["disabledCount"] = json!(2);
    catalog["meta"]["redirectCount"] = json!(1);
    transport.inner.insert_route(
        crate::HttpMethod::Get,
        &url,
        FixtureResponse::ok(serde_json::to_vec(&catalog).unwrap()),
    );
    let connection = connect(&mut transport, "account", "profile").unwrap();
    assert_eq!(
        connection.query(["github".into()], None, 20),
        Err(ConnectionError::DisabledSource)
    );
    assert!(
        connection
            .query(["github-trending-today".into()], None, 20)
            .is_ok()
    );
    catalog["data"]["sources"][2]["disabled"] = json!(false);
    catalog["meta"]["disabledCount"] = json!(1);
    transport.inner.insert_route(
        crate::HttpMethod::Get,
        &url,
        FixtureResponse::ok(serde_json::to_vec(&catalog).unwrap()),
    );
    let connection = connect(&mut transport, "account", "profile").unwrap();
    assert!(
        connection
            .query(["github".into()], None, 20)
            .unwrap()
            .sources
            .contains("github-trending-today")
    );
}

#[test]
fn empty_or_disabled_catalogs_do_not_start_feed_requests() {
    let mut transport = Observed::new("node-a");
    let original = connect(&mut transport, "account", "profile").unwrap();
    let mut app = FeedApplication::default();
    let ticket = app
        .start(original.query(["a".into()], None, 20).unwrap())
        .unwrap();
    let url = transport.inner.sources_url();
    let response = transport
        .inner
        .send_without_redirects(crate::HttpRequest::get(RequestId::new(10), &url))
        .unwrap();
    let mut catalog: Value = serde_json::from_slice(&response.body).unwrap();
    for keep_disabled in [true, false] {
        if keep_disabled {
            catalog["data"]["sources"] = json!([catalog["data"]["sources"][1].clone()]);
            catalog["meta"]["sourceCount"] = json!(1);
        } else {
            catalog["data"]["sources"] = json!([]);
            catalog["meta"]["sourceCount"] = json!(0);
            catalog["meta"]["disabledCount"] = json!(0);
        }
        transport.inner.insert_route(
            crate::HttpMethod::Get,
            &url,
            FixtureResponse::ok(serde_json::to_vec(&catalog).unwrap()),
        );
        let connection = connect(&mut transport, "account", "profile").unwrap();
        assert_eq!(connection.sources().count(), usize::from(keep_disabled));
        assert!(connection.query([], None, 20).is_err());
        assert!(connection.query(["a".into()], None, 20).is_err());
        if keep_disabled {
            assert_eq!(
                connection.query(["b".into()], None, 20),
                Err(ConnectionError::DisabledSource)
            );
        }
        let calls = transport.calls.len();
        assert_eq!(
            connection
                .fetch(&mut transport, &ticket, RequestId::new(103))
                .unwrap_err()
                .failure,
            FeedFailure::InvalidResponse
        );
        assert_eq!(transport.calls.len(), calls);
    }
}

#[test]
fn transport_failure_preserves_feed_but_successful_empty_clears_it() {
    let mut transport = Observed::new("node-a");
    let connection = connect(&mut transport, "account", "profile").unwrap();
    let query = connection.query(["a".into()], None, 20).unwrap();
    let mut app = FeedApplication::default();
    let ticket = app.start(query.clone()).unwrap();
    assert_eq!(
        app.apply(
            &ticket,
            connection.fetch(&mut transport, &ticket, RequestId::new(103))
        ),
        FeedApply::Applied
    );
    let retry = app.start(query.clone()).unwrap();
    transport.fail_at = Some(4);
    assert_eq!(
        app.apply(
            &retry,
            connection.fetch(&mut transport, &retry, RequestId::new(104))
        ),
        FeedApply::Retained(FeedFailure::Transport)
    );
    assert_eq!(app.articles().len(), 1);

    let url = transport.inner.batch_url();
    let response = transport
        .inner
        .send_without_redirects(crate::HttpRequest::post(RequestId::new(10), &url, b"{}"))
        .unwrap();
    let mut batch: Value = serde_json::from_slice(&response.body).unwrap();
    batch["data"][0]["status"] = json!("empty");
    batch["data"][0]["items"] = json!([]);
    batch["meta"]["itemCount"] = json!(0);
    batch["meta"]["unfilteredItemCount"] = json!(0);
    transport.inner.insert_route(
        crate::HttpMethod::Post,
        &url,
        FixtureResponse::ok(serde_json::to_vec(&batch).unwrap()),
    );
    let empty = app.start(query).unwrap();
    assert_eq!(
        app.apply(
            &empty,
            connection.fetch(&mut transport, &empty, RequestId::new(105))
        ),
        FeedApply::Applied
    );
    assert!(app.articles().is_empty());
}
