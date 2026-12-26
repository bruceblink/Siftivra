use std::net::{SocketAddr, TcpListener};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use siftivra_api::{
    HttpRequest, HttpTransport, NetworkErrorKind, RedirectFreeTransport, RequestError, RequestId,
    ResponseError, TransportError, UreqTransport,
};

mod support;

use support::HttpFixture;

fn unused_address() -> SocketAddr {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind unused port");
    listener.local_addr().expect("unused address")
}

#[test]
fn native_transport_returns_success_and_preserves_request_identity() {
    let fixture = HttpFixture::start(200, b"ok", Duration::ZERO);
    let request_id = RequestId::new(101);
    let mut transport = UreqTransport::new();

    let response = transport
        .send(HttpRequest::get(request_id, &fixture.url))
        .expect("fixture response");

    assert_eq!(response.request_id, request_id);
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"ok");
    assert_eq!(
        response.headers.get("content-type"),
        Some(&"application/octet-stream".into())
    );
    fixture.join();
}

#[test]
fn native_transport_keeps_non_success_status_for_decode_boundary() {
    let fixture = HttpFixture::start(503, b"temporarily unavailable", Duration::ZERO);
    let request_id = RequestId::new(102);
    let mut transport = UreqTransport::new();

    let response = transport
        .send(HttpRequest::get(request_id, &fixture.url))
        .expect("HTTP status is still a response");

    assert_eq!(response.request_id, request_id);
    assert_eq!(response.status, 503);
    assert_eq!(response.body, b"temporarily unavailable");
    fixture.join();
}

#[test]
fn native_transport_maps_connection_failure_without_exposing_request_data() {
    let address = unused_address();
    let mut transport = UreqTransport::with_timeout(Duration::from_millis(250));
    let request_id = RequestId::new(103);
    let error = transport
        .send(HttpRequest::get(
            request_id,
            format!("http://{address}/missing"),
        ))
        .expect_err("closed fixture port must fail");

    assert!(matches!(
        error,
        TransportError::Response(ResponseError::Network {
            request_id: id,
            kind: NetworkErrorKind::Connection | NetworkErrorKind::Timeout,
        }) if id == request_id
    ));
    assert!(!error.to_string().contains(address.to_string().as_str()));
}

#[test]
fn native_transport_maps_response_timeout() {
    let fixture = HttpFixture::start(200, b"late", Duration::from_millis(250));
    let request_id = RequestId::new(104);
    let mut transport = UreqTransport::with_timeout(Duration::from_millis(40));

    let error = transport
        .send(HttpRequest::get(request_id, &fixture.url))
        .expect_err("delayed response must hit the timeout");

    assert_eq!(
        error,
        TransportError::Response(ResponseError::Network {
            request_id,
            kind: NetworkErrorKind::Timeout,
        })
    );
    fixture.join();
}

#[test]
fn expired_deadline_never_dispatches_a_native_request() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let address = listener.local_addr().unwrap();
    let request_id = RequestId::new(109);
    let mut transport = UreqTransport::with_timeout(Duration::from_millis(250));
    let result = transport.send_without_redirects_until(
        HttpRequest::get(request_id, format!("http://{address}/fixture")),
        Instant::now(),
    );
    assert_eq!(
        result,
        Err(ResponseError::DeadlineElapsed { request_id }.into())
    );
    assert!(
        matches!(listener.accept(), Err(error) if error.kind() == std::io::ErrorKind::WouldBlock)
    );
    assert!(
        !result
            .unwrap_err()
            .to_string()
            .contains(&address.to_string())
    );
}

#[test]
fn native_deadline_and_configured_timeout_each_bound_stalled_io() {
    for (configured, remaining) in [
        (Duration::from_secs(2), Duration::from_millis(200)),
        (Duration::from_millis(200), Duration::from_secs(2)),
    ] {
        let request_id = RequestId::new(110);
        let (result, elapsed) = stalled_request(request_id, configured, remaining);
        assert_eq!(
            result,
            Err(ResponseError::Network {
                request_id,
                kind: NetworkErrorKind::Timeout,
            }
            .into())
        );
        assert!(
            elapsed < Duration::from_millis(1_300),
            "elapsed {elapsed:?}"
        );
    }
}

fn stalled_request(
    request_id: RequestId,
    configured: Duration,
    remaining: Duration,
) -> (Result<siftivra_api::HttpResponse, TransportError>, Duration) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();
    let (accepted, accepted_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(3);
        let stream = loop {
            match listener.accept() {
                Ok((stream, _)) => break stream,
                Err(error)
                    if error.kind() == std::io::ErrorKind::WouldBlock && Instant::now() < until =>
                {
                    thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("fixture accept failed: {error}"),
            }
        };
        accepted.send(()).unwrap();
        let _ = release_rx.recv_timeout(Duration::from_secs(4));
        drop(stream);
    });
    let mut transport = UreqTransport::with_timeout(configured);
    let started = Instant::now();
    let result = transport.send_without_redirects_until(
        HttpRequest::get(request_id, format!("http://{address}/fixture")),
        started + remaining,
    );
    let elapsed = started.elapsed();
    let accepted = accepted_rx.recv_timeout(Duration::from_secs(3));
    let _ = release.send(());
    server.join().expect("fixture server");
    accepted.expect("request reached the fixture");
    (result, elapsed)
}

#[test]
fn native_transport_rejects_a_body_over_the_effective_limit() {
    let fixture = HttpFixture::start(200, b"12345", Duration::ZERO);
    let request_id = RequestId::new(105);
    let mut transport = UreqTransport::new()
        .with_response_body_limit(4)
        .expect("positive body limit");

    let error = transport
        .send(HttpRequest::get(request_id, &fixture.url))
        .expect_err("oversized body must be rejected");

    assert_eq!(
        error,
        TransportError::Response(ResponseError::BodyTooLarge {
            request_id,
            limit: 4,
            actual: 5,
        })
    );
    fixture.join();
}

#[test]
fn native_transport_rejects_non_http_urls_before_network_io() {
    let mut transport = UreqTransport::new();
    let request_id = RequestId::new(106);

    assert_eq!(
        transport.send(HttpRequest::get(request_id, "file:///tmp/news")),
        Err(TransportError::Request(RequestError::InvalidUrl {
            url: "file:///tmp/news".into(),
        }))
    );
}

#[test]
fn native_transport_rejects_cancelled_and_fenced_late_responses() {
    let cancelled_fixture = HttpFixture::start(200, b"old-cancelled", Duration::from_millis(120));
    let mut transport = UreqTransport::new();
    let cancelled_id = RequestId::new(107);
    let worker_transport = transport.clone();
    let cancelled_url = cancelled_fixture.url.clone();
    let cancelled_worker = thread::spawn(move || {
        let mut worker_transport = worker_transport;
        worker_transport.send(HttpRequest::get(cancelled_id, cancelled_url))
    });
    cancelled_fixture.wait_until_accepted();
    transport.cancel(cancelled_id);
    assert_eq!(
        cancelled_worker.join().expect("cancelled worker"),
        Err(TransportError::Response(ResponseError::Cancelled {
            request_id: cancelled_id,
        }))
    );
    cancelled_fixture.join();

    let fenced_fixture = HttpFixture::start(200, b"old-fenced", Duration::from_millis(120));
    let fenced_id = RequestId::new(108);
    let worker_transport = transport.clone();
    let fenced_url = fenced_fixture.url.clone();
    let fenced_worker = thread::spawn(move || {
        let mut worker_transport = worker_transport;
        worker_transport.send(HttpRequest::get(fenced_id, fenced_url))
    });
    fenced_fixture.wait_until_accepted();
    transport.fence(fenced_id);
    assert_eq!(
        fenced_worker.join().expect("fenced worker"),
        Err(TransportError::Response(ResponseError::Fenced {
            request_id: fenced_id,
        }))
    );
    fenced_fixture.join();
}
