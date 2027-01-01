//! The test-only transport maps the approved synthetic HTTPS endpoint to one
//! fixed loopback service. Production HTTPS and redirect checks are unchanged.
use super::*;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use siftivra_crawler::{
    CrawlerResponseHeaders, ResponseRejection, TransportStatus, UnreachableReason,
};

#[derive(Debug)]
struct LoopbackGet(SocketAddr);

impl CrawlerGet for LoopbackGet {
    fn get(
        &self,
        _: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(2)))
            .build()
            .into();
        let mut request = agent.get(format!("http://{}/feed", self.0));
        if let Some(etag) = &validators.etag {
            request = request.header("If-None-Match", etag);
        }
        if let Some(modified) = &validators.last_modified {
            request = request.header("If-Modified-Since", modified);
        }
        let Ok(response) = request.call() else {
            return Ok(CrawlerHttpResponse::transport_failure(
                TransportStatus::ConnectionFailed,
            ));
        };
        let status = response.status().as_u16();
        let headers = CrawlerResponseHeaders {
            etag: crate::bounded_header(&response, "etag"),
            last_modified: crate::bounded_header(&response, "last-modified"),
            retry_after: None,
        };
        let body = response
            .into_body()
            .with_config()
            .limit(endpoint.request_policy.max_response_bytes as u64)
            .read_to_vec()
            .expect("bounded synthetic response");
        let mut result = CrawlerHttpResponse::status(status, &endpoint.url, body);
        result.headers = headers;
        Ok(result)
    }

    fn cancel(&self, _: CrawlerRequestId) {}
    fn fence(&self, _: CrawlerRequestId) {}
}

fn accept(listener: &TcpListener) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                stream
                    .set_write_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "fixture request did not arrive");
                thread::sleep(Duration::from_millis(5));
            }
            Err(error) => panic!("fixture accept: {error}"),
        }
    }
}

fn serve_once(listener: &TcpListener, status: &str, etag: &str, body: &[u8]) -> String {
    let mut stream = accept(listener);
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        assert!(request.len() < 8192, "fixture header limit");
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        request.push(byte[0]);
    }
    write!(
        stream,
        "HTTP/1.1 {status}\r\nETag: {etag}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    String::from_utf8(request).unwrap().to_ascii_lowercase()
}

fn tick(runtime: &mut CrawlerRuntime, now: u64) -> CrawlerOutcome {
    runtime
        .run_once("source-a", "rss", now, None, None)
        .unwrap()
}

#[test]
fn conditional_refresh_never_binds_validators_to_a_missing_or_invalid_batch() {
    const CORRECTION: &[u8] = br#"<rss version="2.0"><channel><item><guid>item-1</guid><title>Corrected One</title><link>https://example.test/one</link></item></channel></rss>"#;
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        [
            serve_once(&listener, "304 Not Modified", "\"orphan\"", b""),
            serve_once(&listener, "200 OK", "\"v1\"", RSS),
            serve_once(&listener, "304 Not Modified", "\"v1\"", b""),
            serve_once(&listener, "200 OK", "\"v2\"", CORRECTION),
            serve_once(&listener, "200 OK", "\"invalid\"", b"<bad"),
        ]
    });
    let mut runtime = CrawlerRuntime::from_registry_with_getter(
        registry(),
        "source-a",
        "rss",
        NOW,
        Arc::new(LoopbackGet(address)),
    )
    .unwrap();

    assert!(matches!(
        tick(&mut runtime, NOW),
        CrawlerOutcome::InvalidResponse {
            reason: ResponseRejection::MissingCachedBatch
        }
    ));
    let orphan_state = runtime.state("source-a", "rss").unwrap().clone();
    let first = tick(&mut runtime, NOW + 120_000);
    let CrawlerOutcome::Parsed { batch: first } = first else {
        panic!("first success")
    };
    assert_eq!(first.items[0].item.title, "One");
    assert_eq!(
        tick(&mut runtime, NOW + 240_000),
        CrawlerOutcome::NotModified {
            retained_batch: Some(first.clone())
        }
    );
    let changed = tick(&mut runtime, NOW + 360_000);
    let CrawlerOutcome::Parsed { batch: changed } = changed else {
        panic!("correction")
    };
    assert_eq!(changed.items[0].id(), first.items[0].id());
    assert_eq!(changed.items[0].item.title, "Corrected One");
    assert_eq!(first.items[0].item.title, "One");
    assert!(matches!(
        tick(&mut runtime, NOW + 480_000),
        CrawlerOutcome::InvalidPayload { .. }
    ));
    let requests = worker.join().unwrap();
    let due = runtime.next_allowed_at_millis("source-a", "rss").unwrap();
    assert_eq!(
        tick(&mut runtime, due),
        CrawlerOutcome::Unreachable {
            reason: UnreachableReason::ConnectionFailed
        }
    );
    let state = runtime.state("source-a", "rss").unwrap();
    assert_eq!(state.last_success_at_millis, Some(NOW + 360_000));
    assert_eq!(state.last_batch.as_ref(), Some(&changed));
    assert_eq!(state.validators.etag.as_deref(), Some("\"v2\""));

    assert_eq!(orphan_state.validators, ResponseValidators::default());
    assert!(!requests[0].contains("if-none-match:"));
    assert!(!requests[1].contains("if-none-match:"));
    assert!(requests[2].contains("if-none-match: \"v1\""));
    assert!(requests[3].contains("if-none-match: \"v1\""));
    assert!(requests[4].contains("if-none-match: \"v2\""));
}

#[test]
fn preview_does_not_seed_the_first_subscribed_http_request() {
    let mut sources = registry();
    sources.opt_out("source-a", "rss").unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let getter = Arc::new(LoopbackGet(listener.local_addr().unwrap()));
    let worker = thread::spawn(move || {
        [
            serve_once(&listener, "200 OK", "\"preview\"", RSS),
            serve_once(&listener, "304 Not Modified", "\"preview\"", b""),
            serve_once(&listener, "200 OK", "\"subscribed\"", EMPTY_RSS),
        ]
    });

    let preview = sources
        .preview_feed_once("source-a", "rss", NOW, |url, policy| {
            assert_eq!(url, endpoint_url("source-a"));
            let mut endpoint =
                CrawlerEndpoint::new("source-a", "rss", url, CrawlerSourceKind::Rss).unwrap();
            endpoint.request_policy = *policy;
            getter
                .get(None, &endpoint, &ResponseValidators::default())
                .unwrap()
        })
        .unwrap();
    assert!(
        matches!(preview, CrawlerOutcome::Parsed { batch } if batch.items[0].item.title == "One")
    );
    assert!(matches!(
        sources.endpoint_for_schedule("source-a", "rss", NOW),
        Err(RegistryError::NotOptedIn { .. })
    ));

    sources.opt_in("source-a", "rss", NOW).unwrap();
    let mut runtime =
        CrawlerRuntime::from_registry_with_getter(sources, "source-a", "rss", NOW, getter).unwrap();
    assert!(matches!(
        tick(&mut runtime, NOW),
        CrawlerOutcome::InvalidResponse {
            reason: ResponseRejection::MissingCachedBatch
        }
    ));
    assert!(
        matches!(tick(&mut runtime, NOW + 120_000), CrawlerOutcome::Parsed { batch } if batch.items.is_empty())
    );
    for request in worker.join().unwrap() {
        assert!(request.starts_with("get /feed "));
        assert!(!request.contains("if-none-match:"));
        assert!(!request.contains("if-modified-since:"));
    }
    assert_eq!(
        runtime
            .state("source-a", "rss")
            .unwrap()
            .validators
            .etag
            .as_deref(),
        Some("\"subscribed\"")
    );
}
