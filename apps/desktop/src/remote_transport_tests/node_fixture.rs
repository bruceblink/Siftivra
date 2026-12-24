use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use super::{accept_business_with_catalog, read_http_request};
use serde_json::Value;

pub(super) const NODE_BODY: &[u8] = br#"{
    "data": {
        "node": {"id": "test-node", "name": "LatestNews", "version": "1"},
        "apiBasePath": "/api",
        "endpoints": {
            "node": "/api/v1/node", "sources": "/api/v1/sources",
            "sourceBatch": "/api/v1/sources/batch", "articleSearch": "/api/v1/articles/search",
            "articleEvent": "/api/v1/events/{eventId}"
        }
    },
    "meta": {"generatedAt": 1780000000000}, "errors": []
}"#;

/// Builds a directory matching the sources in an existing batch response.
pub(crate) fn batch_catalog(responses: &[Vec<u8>]) -> Vec<u8> {
    let ids = responses
        .iter()
        .find_map(|response| {
            let body: serde_json::Value = serde_json::from_slice(response).ok()?;
            body["meta"]["filters"]["sourceIds"].as_array().cloned()
        })
        .unwrap_or_else(|| vec![serde_json::json!("hackernews")]);
    let mut catalog: serde_json::Value =
        serde_json::from_slice(crate::feed::FIXTURE_SOURCES_JSON).unwrap();
    let template = catalog["data"]["sources"][0].clone();
    catalog["data"]["sources"] = serde_json::Value::Array(
        ids.iter()
            .map(|id| {
                let mut source = template.clone();
                source["id"] = id.clone();
                source["name"] = id.clone();
                source["title"] = id.clone();
                source
            })
            .collect(),
    );
    catalog["meta"]["sourceCount"] = serde_json::json!(ids.len());
    catalog["meta"]["disabledCount"] = serde_json::json!(0);
    serde_json::to_vec(&catalog).unwrap()
}

pub(crate) fn is_batch_response(body: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .is_some_and(|value| value["meta"]["filters"]["sourceIds"].is_array())
}

/// A scripted refresh that discovers a node but has no business request.
pub(crate) fn node_only() -> Vec<u8> {
    Vec::new()
}

/// Answers a final node-only refresh after an empty catalog.
pub(crate) fn serve_node_once(listener: &TcpListener) {
    listener.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut stream = loop {
        match listener.accept() {
            Ok((stream, _)) => break stream,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                assert!(Instant::now() < deadline, "missing node-only request");
                thread::sleep(Duration::from_millis(1));
            }
            Err(error) => panic!("node-only accept failed: {error}"),
        }
    };
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let request = read_http_request(&mut stream);
    assert!(request.starts_with(b"GET /api/v1/node "));
    write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        NODE_BODY.len()
    )
    .unwrap();
    stream.write_all(NODE_BODY).unwrap();
    listener.set_nonblocking(false).unwrap();
}

/// Empty entries expect one node-only request. Other entries describe the
/// business responses; any prerequisite node and catalog requests are served.
pub(crate) fn directory_server(
    responses: Vec<Vec<u8>>,
) -> (String, thread::JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let mut requests = Vec::new();
        let mut catalog = None;
        for response in responses {
            if response.is_empty() {
                serve_node_once(&listener);
                continue;
            }
            if serde_json::from_slice::<Value>(&response)
                .ok()
                .is_some_and(|body| body["data"]["sources"].is_array())
            {
                catalog = Some(response.clone());
            }
            let automatic = is_batch_response(&response).then(|| {
                catalog
                    .clone()
                    .unwrap_or_else(|| batch_catalog(std::slice::from_ref(&response)))
            });
            let (mut stream, _) = accept_business_with_catalog(&listener, automatic.as_deref());
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                assert!(headers.len() + line.len() < 8192);
                headers.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let length = headers.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().unwrap())
            });
            let request = if headers.starts_with("GET /api/v1/sources ") {
                Value::Null
            } else {
                assert!(headers.starts_with("POST /api/v1/sources/batch "));
                let length = length.unwrap();
                assert!(length <= 8192);
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                serde_json::from_slice(&body).unwrap()
            };
            requests.push(request);
            drop(reader);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", response.len()).unwrap();
            stream.write_all(&response).unwrap();
        }
        requests
    });
    (format!("http://{address}"), worker)
}
