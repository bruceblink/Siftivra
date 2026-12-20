use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use siftivra_api::{
    HttpRequest, HttpTransport, NetworkErrorKind, RequestError, RequestId, ResponseError,
    TransportError, UreqTransport,
};

struct HttpFixture {
    url: String,
    accepted: Arc<AtomicBool>,
    worker: JoinHandle<()>,
}

impl HttpFixture {
    fn start(status: u16, body: &'static [u8], delay: Duration) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local fixture");
        let address = listener.local_addr().expect("fixture address");
        let accepted = Arc::new(AtomicBool::new(false));
        let accepted_by_worker = Arc::clone(&accepted);
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept fixture request");
            accepted_by_worker.store(true, Ordering::Release);
            read_request(&mut stream);
            thread::sleep(delay);
            let reason = match status {
                200 => "OK",
                503 => "Service Unavailable",
                _ => "Fixture Response",
            };
            let response = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
            let _ = stream.write_all(body);
        });
        Self {
            url: format!("http://{address}/fixture"),
            accepted,
            worker,
        }
    }

    fn wait_until_accepted(&self) {
        for _ in 0..1_000 {
            if self.accepted.load(Ordering::Acquire) {
                return;
            }
            thread::sleep(Duration::from_millis(1));
        }
        panic!("fixture did not accept a request");
    }

    fn join(self) {
        self.worker.join().expect("fixture worker");
    }
}

fn read_request(stream: &mut TcpStream) {
    let mut request = [0_u8; 8 * 1024];
    let _ = stream.read(&mut request);
}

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
