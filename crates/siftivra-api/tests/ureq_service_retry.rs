use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use siftivra_api::{
    HttpRequest, HttpTransport, RequestError, RequestId, ResponseError, ServiceRetryDelays,
    TransportError, UreqTransport,
};

fn accept(listener: &TcpListener) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "local request was not received");
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) => panic!("local accept failed: {error}"),
        }
    }
}

#[test]
fn late_cancelled_response_still_records_a_delay_before_body_failure() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (accepted_tx, accepted_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        let mut stream = accept(&listener);
        read_headers(&mut stream);
        accepted_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        stream.write_all(b"HTTP/1.1 503 Unavailable\r\nRetry-After: 60\r\nContent-Length: 100\r\nConnection: close\r\n\r\nx").unwrap();
        drop(stream);
        done_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    });
    let mut control =
        UreqTransport::new().with_service_retry_delays(&base, ServiceRetryDelays::default());
    let mut transport = control.clone();
    let first_id = RequestId::new(4);
    let url = format!("{base}/api/v1/node");
    let worker = thread::spawn(move || transport.send(HttpRequest::get(first_id, url)));
    accepted_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    control.cancel_request(first_id);
    release_tx.send(()).unwrap();
    assert_eq!(
        worker.join().unwrap(),
        Err(ResponseError::Cancelled {
            request_id: first_id
        }
        .into())
    );
    let second_id = RequestId::new(5);
    assert!(matches!(
        control.send(HttpRequest::get(second_id, format!("{base}/api/v1/sources"))),
        Err(TransportError::Response(ResponseError::RetryAfter { request_id, .. })) if request_id == second_id
    ));
    done_tx.send(()).unwrap();
    server.join().unwrap();
}

#[test]
fn configured_scope_rejects_other_origins_and_sibling_paths_without_dispatch() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}/service", listener.local_addr().unwrap());
    let mut transport =
        UreqTransport::new().with_service_retry_delays(&base, ServiceRetryDelays::default());
    let id = RequestId::new(6);
    for url in [
        format!("{base}-other/api/v1/node"),
        "http://127.0.0.1:1/api/v1/node".into(),
    ] {
        assert_eq!(
            transport.send(HttpRequest::get(id, url)),
            Err(RequestError::OutsideServiceScope { request_id: id }.into())
        );
    }
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

fn read_headers(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut bytes = Vec::new();
    while !bytes.ends_with(b"\r\n\r\n") {
        let mut byte = [0];
        stream.read_exact(&mut byte).unwrap();
        bytes.push(byte[0]);
        assert!(bytes.len() < 16_384);
    }
}

#[test]
fn retry_after_blocks_shared_clones_without_dispatching_and_is_scoped() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let (done_tx, done_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        let mut stream = accept(&listener);
        read_headers(&mut stream);
        stream.write_all(b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 60\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        drop(stream);
        done_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        assert_eq!(
            listener.accept().unwrap_err().kind(),
            std::io::ErrorKind::WouldBlock
        );
    });
    let delays = ServiceRetryDelays::default();
    let mut transport = UreqTransport::new().with_service_retry_delays(&base, delays.clone());
    let mut clone = transport.clone();
    let first = transport
        .send(HttpRequest::get(
            RequestId::new(1),
            format!("{base}/api/v1/node"),
        ))
        .unwrap();
    assert_eq!(first.status, 429);
    let request_id = RequestId::new(2);
    let error = clone
        .send(HttpRequest::get(
            request_id,
            format!("{base}/api/v1/sources"),
        ))
        .unwrap_err();
    assert!(
        matches!(error, TransportError::Response(ResponseError::RetryAfter { request_id: id, remaining }) if id == request_id && remaining > Duration::ZERO && remaining <= Duration::from_secs(60))
    );
    assert_eq!(error.to_string(), "request 2 must retry after 60 s");
    assert!(!error.to_string().contains(&base));
    done_tx.send(()).unwrap();
    server.join().unwrap();

    let other = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    other.set_nonblocking(true).unwrap();
    let other_base = format!("http://{}", other.local_addr().unwrap());
    let server = thread::spawn(move || {
        let mut stream = accept(&other);
        read_headers(&mut stream);
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
            .unwrap();
    });
    let mut other_transport = UreqTransport::new().with_service_retry_delays(&other_base, delays);
    assert_eq!(
        other_transport
            .send(HttpRequest::get(
                RequestId::new(3),
                format!("{other_base}/api/v1/node")
            ))
            .unwrap()
            .body,
        b"ok"
    );
    server.join().unwrap();
}
