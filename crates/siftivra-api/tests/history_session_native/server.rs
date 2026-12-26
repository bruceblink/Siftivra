//! A bounded HTTP server for synthetic history-session tests.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::{Value, json};

use super::{CATALOG, NODE, SINCE, WAIT};

pub(super) struct Reply {
    pub status: u16,
    pub body: Value,
    pub gate: Option<(Sender<()>, Receiver<()>)>,
    retry_after: Option<&'static str>,
}

impl Reply {
    pub fn json(body: Value) -> Self {
        Self {
            status: 200,
            body,
            gate: None,
            retry_after: None,
        }
    }

    pub fn unavailable() -> Self {
        Self {
            status: 503,
            body: json!({"error": "synthetic failure"}),
            gate: None,
            retry_after: None,
        }
    }

    pub fn limited() -> Self {
        Self {
            status: 429,
            body: json!({"error": "synthetic rate limit"}),
            gate: None,
            retry_after: Some("120"),
        }
    }

    pub fn gated(mut self, entered: Sender<()>, release: Receiver<()>) -> Self {
        self.gate = Some((entered, release));
        self
    }
}

pub(super) struct Server {
    pub endpoint: String,
    requests: Arc<Mutex<Vec<String>>>,
    replies: Arc<Mutex<VecDeque<Reply>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    pub fn start(node: &'static str) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind loopback fixture");
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let replies = Arc::new(Mutex::new(VecDeque::<Reply>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_requests = Arc::clone(&requests);
        let worker_replies = Arc::clone(&replies);
        let worker_stop = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            while !worker_stop.load(Ordering::Acquire) {
                let mut stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(error) => panic!("accept loopback request: {error}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(WAIT)).unwrap();
                stream.set_write_timeout(Some(WAIT)).unwrap();
                let path = read_path(&mut stream);
                worker_requests.lock().unwrap().push(path.clone());
                let reply = match path.as_str() {
                    NODE => Reply::json(node_body(node)),
                    CATALOG => Reply::json(catalog_body()),
                    _ => worker_replies
                        .lock()
                        .unwrap()
                        .pop_front()
                        .expect("unexpected history request"),
                };
                if let Some((entered, release)) = reply.gate {
                    let _ = entered.send(());
                    let _ = release.recv_timeout(WAIT);
                }
                let body = serde_json::to_vec(&reply.body).unwrap();
                let retry = reply
                    .retry_after
                    .map_or_else(String::new, |value| format!("Retry-After: {value}\r\n"));
                let header = format!(
                    "HTTP/1.1 {} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{retry}Connection: close\r\n\r\n",
                    reply.status,
                    body.len()
                );
                let _ = stream
                    .write_all(header.as_bytes())
                    .and_then(|()| stream.write_all(&body));
            }
        });
        Self {
            endpoint,
            requests,
            replies,
            stop,
            worker: Some(worker),
        }
    }

    pub fn reply(&self, reply: Reply) {
        self.replies.lock().unwrap().push_back(reply);
    }

    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let result = worker.join();
            if !thread::panicking() {
                result.expect("loopback server joined");
            }
        }
    }
}

fn read_path(stream: &mut TcpStream) -> String {
    let mut header = Vec::new();
    let mut byte = [0];
    while !header.ends_with(b"\r\n\r\n") {
        assert!(header.len() < 16_384);
        stream.read_exact(&mut byte).expect("read request header");
        header.push(byte[0]);
    }
    let header = String::from_utf8(header).unwrap();
    let mut request_line = header.lines().next().unwrap().split_whitespace();
    let method = request_line.next().unwrap();
    let path = request_line.next().unwrap().to_owned();
    if path == "/api/v1/sources/batch" {
        assert_eq!(method, "POST");
    } else {
        assert_eq!(method, "GET");
    }
    // Consume the bounded POST body before replying to a batch read.
    let length = header
        .lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, value)| value.trim().parse::<usize>().unwrap());
    assert!(length <= 16_384);
    let mut body = vec![0; length];
    stream.read_exact(&mut body).expect("read request body");
    path
}

fn node_body(node: &str) -> Value {
    json!({
        "data": {"node": {"id": node, "name": "Synthetic node", "version": "1"},
            "apiBasePath": "/api", "endpoints": {"node": NODE, "sources": CATALOG,
            "sourceBatch": "/api/v1/sources/batch", "articleSearch": "/api/v1/articles/search"}},
        "meta": {"generatedAt": SINCE}, "errors": []
    })
}

fn catalog_body() -> Value {
    json!({
        "data": {"sources": [{"id": "rss", "name": "RSS", "interval": 120,
            "color": "#123456", "type": "normal", "disabled": false}], "columns": []},
        "meta": {"generatedAt": SINCE, "sourceCount": 1, "disabledCount": 0,
            "redirectCount": 0, "columnCount": 0}, "errors": []
    })
}
