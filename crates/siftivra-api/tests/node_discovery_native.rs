use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

use siftivra_api::{HttpRequest, HttpTransport, RequestId, UreqTransport, discover_node};

fn accept_with_deadline(listener: &TcpListener) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).expect("set blocking stream");
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "local request timed out");
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) => panic!("local accept failed: {error}"),
        }
    }
}

fn read_request_line(stream: &TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("set read timeout");
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read request line");
    let request_line = line.clone();
    while !line.is_empty() && line != "\r\n" {
        line.clear();
        reader.read_line(&mut line).expect("read request header");
    }
    request_line
}

#[test]
fn node_discovery_does_not_follow_redirects_while_regular_requests_do() {
    let source = TcpListener::bind(("127.0.0.1", 0)).expect("bind source");
    let target = TcpListener::bind(("127.0.0.1", 0)).expect("bind target");
    source.set_nonblocking(true).unwrap();
    target.set_nonblocking(true).unwrap();
    let base = format!("http://{}", source.local_addr().unwrap());
    let location = format!("http://{}/redirected", target.local_addr().unwrap());
    let target_requests = Arc::new(AtomicUsize::new(0));
    let target_count = Arc::clone(&target_requests);
    let target_worker = thread::spawn(move || {
        let mut stream = accept_with_deadline(&target);
        target_count.fetch_add(1, Ordering::SeqCst);
        assert_eq!(read_request_line(&stream), "GET /redirected HTTP/1.1\r\n");
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
            .unwrap();
    });
    let source_worker = thread::spawn(move || {
        for _ in 0..2 {
            let mut stream = accept_with_deadline(&source);
            assert_eq!(read_request_line(&stream), "GET /api/v1/node HTTP/1.1\r\n");
            let response = format!(
                "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            stream.write_all(response.as_bytes()).unwrap();
        }
    });

    let mut transport = UreqTransport::with_timeout(Duration::from_secs(2));
    assert!(discover_node(RequestId::new(1), &base, &mut transport).is_err());
    assert_eq!(target_requests.load(Ordering::SeqCst), 0);

    let response = transport
        .send(HttpRequest::get(
            RequestId::new(2),
            format!("{base}/api/v1/node"),
        ))
        .expect("ordinary request follows the redirect");
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"ok");
    source_worker.join().unwrap();
    target_worker.join().unwrap();
    assert_eq!(target_requests.load(Ordering::SeqCst), 1);
}
