use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use siftivra_api::{
    HttpRequest, HttpTransport, RequestId, ResponseError, SourceBatchRequest, TransportError,
    UreqTransport, build_article_search_request, build_source_batch_request,
};
use siftivra_contract::ArticleSearchRequest;

fn accept_with_deadline(listener: &TcpListener) -> TcpStream {
    let deadline = Instant::now() + Duration::from_secs(4);
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                stream.set_nonblocking(false).unwrap();
                return stream;
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "missing local request");
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) => panic!("local accept failed: {error}"),
        }
    }
}

fn request_line(stream: &TcpStream) -> String {
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let first = line.clone();
    let mut length = 0;
    loop {
        line.clear();
        assert_ne!(reader.read_line(&mut line).unwrap(), 0);
        if line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    reader.read_exact(&mut vec![0; length]).unwrap();
    first
}

#[test]
fn explicit_policy_blocks_source_and_history_redirects_but_default_still_follows() {
    let source = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let target = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    source.set_nonblocking(true).unwrap();
    target.set_nonblocking(true).unwrap();
    let base = format!("http://{}", source.local_addr().unwrap());
    let location = format!("http://{}/target", target.local_addr().unwrap());
    let server = thread::spawn(move || {
        let mut lines = Vec::new();
        for _ in 0..3 {
            let mut stream = accept_with_deadline(&source);
            lines.push(request_line(&stream));
            write!(stream, "HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
        }
        lines
    });
    let default = UreqTransport::with_timeout(Duration::from_secs(2));
    let mut restricted = default.clone().without_redirects();
    let mut cloned = restricted.clone();
    let source_request = build_source_batch_request(
        RequestId::new(1),
        &base,
        &SourceBatchRequest {
            source_ids: vec!["rss".into()],
            columns: vec![],
            types: vec![],
            since: None,
            limit: Some(20),
            latest: false,
        },
    )
    .unwrap();
    let history_request = build_article_search_request(
        RequestId::new(2),
        &base,
        &ArticleSearchRequest {
            query: "rust".into(),
            source_id: None,
            since: None,
            limit: 20,
        },
    )
    .unwrap();
    assert_eq!(restricted.send(source_request).unwrap().status, 302);
    assert_eq!(cloned.send(history_request).unwrap().status, 302);
    assert_eq!(
        target.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );

    let target_worker = thread::spawn(move || {
        let mut stream = accept_with_deadline(&target);
        assert_eq!(request_line(&stream), "GET /target HTTP/1.1\r\n");
        stream
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
            .unwrap();
    });
    let mut default = default;
    assert_eq!(
        default
            .send(HttpRequest::get(
                RequestId::new(3),
                format!("{base}/ordinary")
            ))
            .unwrap()
            .body,
        b"ok"
    );
    let lines = server.join().unwrap();
    assert_eq!(lines[0], "POST /api/v1/sources/batch HTTP/1.1\r\n");
    assert!(lines[1].starts_with("GET /api/v1/articles/search?"));
    assert_eq!(lines[2], "GET /ordinary HTTP/1.1\r\n");
    target_worker.join().unwrap();
}

#[test]
fn policy_clones_share_existing_cancellation_and_fence_marks() {
    let mut original = UreqTransport::new();
    let cancelled = RequestId::new(4);
    let fenced = RequestId::new(5);
    original.cancel(cancelled);
    let mut restricted = original.clone().without_redirects();
    let mut clone = restricted.clone();
    restricted.fence(fenced);
    for (id, error) in [
        (
            cancelled,
            ResponseError::Cancelled {
                request_id: cancelled,
            },
        ),
        (fenced, ResponseError::Fenced { request_id: fenced }),
    ] {
        assert_eq!(
            clone.send(HttpRequest::get(id, "http://127.0.0.1:9")),
            Err(TransportError::Response(error))
        );
    }
}
