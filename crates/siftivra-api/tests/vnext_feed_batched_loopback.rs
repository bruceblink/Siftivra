//! Exercise complete multi-request Feed refreshes over synthetic loopback HTTP.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use siftivra_api::UreqTransport;
use siftivra_api::vnext_feed::FeedConnection;
use siftivra_api::vnext_feed::worker::{ReadClient, ReadOutcome, ReadOwner, ReadReap};
use siftivra_core::vnext::feed::{
    FeedApplication, FeedApply, FeedFailure, FeedSourceStatus, SourceFailureReason,
};

const WAIT: Duration = Duration::from_secs(5);
const SINCE: u64 = 1_797_000_000_000;
const NODE: &str = "/api/v1/node";
const CATALOG: &str = "/api/v1/sources";
const BATCH: &str = "/api/v1/sources/batch";
const COMPLETE: u8 = 0;
const SECOND_UNAVAILABLE: u8 = 1;
const SECOND_PARTIAL: u8 = 2;
const EMPTY: u8 = 3;
const UPDATED: u8 = 4;
const TIMEOUT_SECOND: u8 = 5;

#[path = "vnext_feed_batched_loopback/deadline.rs"]
mod deadline;

fn source_id(index: usize) -> String {
    format!("source-{index:03}")
}

struct Request {
    method: String,
    path: String,
    body: Vec<u8>,
}

struct Gate {
    entered: Sender<()>,
    release: Receiver<()>,
}

/// Only loopback sockets are accepted. Stop and join the server even if a
/// test assertion fails. Socket reads and writes have finite deadlines.
struct Server {
    endpoint: String,
    mode: Arc<AtomicU8>,
    batch_index: Arc<AtomicUsize>,
    requests: Arc<Mutex<Vec<Request>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    fn start() -> Self {
        Self::start_with_gate(None)
    }

    fn start_with_gate(gate: Option<Gate>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let mode = Arc::new(AtomicU8::new(COMPLETE));
        let batch_index = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_mode = Arc::clone(&mode);
        let worker_index = Arc::clone(&batch_index);
        let worker_requests = Arc::clone(&requests);
        let worker_stop = Arc::clone(&stop);
        let worker = thread::spawn(move || {
            let mut gate = gate;
            while !worker_stop.load(Ordering::Acquire) {
                let mut stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(error) => panic!("loopback accept: {error}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream.set_read_timeout(Some(WAIT)).unwrap();
                stream.set_write_timeout(Some(WAIT)).unwrap();
                let request = read_request(&mut stream);
                let (status, body) = match request.path.as_str() {
                    NODE => (200, node_response()),
                    CATALOG => (200, catalog_response()),
                    BATCH => {
                        let index = worker_index.fetch_add(1, Ordering::AcqRel);
                        let mode = worker_mode.load(Ordering::Acquire);
                        let payload: Value = serde_json::from_slice(&request.body).unwrap();
                        batch_response(&payload, index, mode)
                    }
                    path => panic!("unexpected loopback route {path}"),
                };
                worker_requests.lock().unwrap().push(request);
                if worker_mode.load(Ordering::Acquire) == TIMEOUT_SECOND
                    && worker_index.load(Ordering::Acquire) == 2
                    && let Some(gate) = gate.take()
                {
                    let _ = gate.entered.send(());
                    let _ = gate.release.recv_timeout(WAIT);
                }
                let bytes = serde_json::to_vec(&body).unwrap();
                let header = format!(
                    "HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                );
                let _ = stream
                    .write_all(header.as_bytes())
                    .and_then(|()| stream.write_all(&bytes));
            }
        });
        Self {
            endpoint,
            mode,
            batch_index,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn set_mode(&self, mode: u8) {
        self.batch_index.store(0, Ordering::Release);
        self.mode.store(mode, Ordering::Release);
        self.requests.lock().unwrap().clear();
    }

    /// Validate each actual wire request against the exact expected partition.
    fn assert_batches(&self, expected: usize) {
        let requests = self.requests.lock().unwrap();
        let batches: Vec<_> = requests
            .iter()
            .filter(|request| request.path == BATCH)
            .collect();
        assert_eq!(batches.len(), expected);
        for (index, request) in batches.into_iter().enumerate() {
            assert_eq!(request.method, "POST");
            let payload: Value = serde_json::from_slice(&request.body).unwrap();
            let first = index * 100;
            let last = (first + 100).min(201);
            let ids: Vec<_> = (first..last).map(source_id).collect();
            assert_eq!(payload["sources"], json!(ids));
            assert_eq!(payload["since"], SINCE);
            assert_eq!(payload["limit"], 20);
            assert!(payload.get("column").is_none());
            assert!(payload.get("type").is_none());
            assert!(payload.get("latest").is_none());
        }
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

fn read_request(stream: &mut TcpStream) -> Request {
    let mut header = Vec::new();
    let mut byte = [0];
    while !header.ends_with(b"\r\n\r\n") {
        assert!(header.len() < 16_384, "request header too large");
        stream.read_exact(&mut byte).expect("read request header");
        header.push(byte[0]);
    }
    let header = String::from_utf8(header).unwrap();
    let mut lines = header.split("\r\n");
    let mut request_line = lines.next().unwrap().split_whitespace();
    let method = request_line.next().unwrap().to_owned();
    let path = request_line.next().unwrap().to_owned();
    let length = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, value)| value.trim().parse::<usize>().unwrap());
    assert!(length <= 65_536, "request body too large");
    let mut body = vec![0; length];
    stream
        .read_exact(&mut body)
        .expect("read full request body");
    Request { method, path, body }
}

fn node_response() -> Value {
    json!({
        "data": {
            "node": {"id": "node-a", "name": "Synthetic node", "version": "1"},
            "apiBasePath": "/api",
            "endpoints": {"node": NODE, "sources": CATALOG, "sourceBatch": BATCH,
                "articleSearch": "/api/v1/articles/search"}
        },
        "meta": {"generatedAt": SINCE}, "errors": []
    })
}

fn catalog_response() -> Value {
    let sources: Vec<_> = (0..201)
        .map(|index| {
            let id = source_id(index);
            json!({"id": id, "name": id, "interval": 120, "color": "#123456",
                "type": "normal", "disabled": false})
        })
        .collect();
    json!({
        "data": {"sources": sources, "columns": []},
        "meta": {"generatedAt": SINCE, "sourceCount": 201, "disabledCount": 0,
            "redirectCount": 0, "columnCount": 0},
        "errors": []
    })
}

fn batch_response(payload: &Value, index: usize, mode: u8) -> (u16, Value) {
    if mode == SECOND_UNAVAILABLE && index == 1 {
        return (503, json!({"error": "synthetic unavailable"}));
    }
    let ids: Vec<String> = serde_json::from_value(payload["sources"].clone()).unwrap();
    let omitted: Vec<String> = if mode == SECOND_PARTIAL && index == 1 {
        vec![ids[0].clone()]
    } else {
        Vec::new()
    };
    let data: Vec<_> = ids
        .iter()
        .filter(|id| !omitted.contains(id))
        .map(|id| {
            let url = match id.as_str() {
                "source-000" => "https://example.test/shared".to_owned(),
                "source-200" => "https://EXAMPLE.test:443/shared".to_owned(),
                _ => format!("https://example.test/{id}"),
            };
            let items = if mode == EMPTY {
                vec![]
            } else {
                let title = if mode == COMPLETE {
                    "Synthetic article"
                } else {
                    "Updated synthetic article"
                };
                vec![json!({"id": id, "title": title, "url": url,
                    "pubDate": SINCE + 1})]
            };
            let status = if items.is_empty() {
                "empty"
            } else if index == 2 {
                "cache"
            } else {
                "success"
            };
            json!({"id": id, "status": status, "updatedTime": SINCE + index as u64, "items": items})
        })
        .collect();
    let count = if mode == EMPTY { 0 } else { data.len() };
    let errors: Vec<_> = omitted
        .iter()
        .map(|id| json!({"sourceId": id, "code": "SOURCE_NOT_FOUND", "message": "Synthetic failure"}))
        .collect();
    (
        200,
        json!({
            "data": data,
            "meta": {"generatedAt": SINCE + 1000 + index as u64, "requestedSourceCount": ids.len(),
                "resolvedSourceCount": data.len(), "partial": !omitted.is_empty(),
                "omittedSourceIds": omitted, "itemCount": count, "unfilteredItemCount": count,
                "filters": {"sourceIds": ids, "columns": [], "types": [], "since": SINCE, "limit": 20}},
            "errors": errors
        }),
    )
}

fn event(client: &ReadClient, wakes: &Receiver<()>, id: siftivra_api::RequestId) -> ReadOutcome {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(event) = client.poll() {
            assert_eq!(event.request_id, id);
            return event.outcome;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("read worker wakes before deadline");
    }
}

fn refresh(
    client: &ReadClient,
    wakes: &Receiver<()>,
    app: &mut FeedApplication,
    connection: &FeedConnection,
) -> FeedApply {
    let query = connection
        .query((0..201).map(source_id), Some(SINCE), 20)
        .expect("201-source query is supported");
    let ticket = app.start(query).unwrap();
    let id = client.fetch(connection.clone(), ticket.clone()).unwrap();
    let ReadOutcome::Feed {
        ticket: received,
        result,
    } = event(client, wakes, id)
    else {
        panic!("expected a Feed result");
    };
    assert_eq!(received, ticket);
    app.apply_prepared_read(&ticket, result, Arc::default())
}

fn assert_batch_updates(app: &FeedApplication, empty: bool) {
    let view = app.view("");
    let updates = view.source_updates().unwrap();
    assert_eq!(updates.len(), 201);
    for index in 0..201 {
        let update = updates[&source_id(index)];
        let batch = index / 100;
        let status = match (empty, batch) {
            (true, _) => FeedSourceStatus::Empty,
            (false, 2) => FeedSourceStatus::Cached,
            _ => FeedSourceStatus::Fetched,
        };
        assert_eq!(update.status, status);
        assert_eq!(update.updated_at_ms, Some(SINCE + batch as u64));
    }
    if !empty {
        assert_batch_observation_times(app);
    }
}

fn assert_batch_observation_times(app: &FeedApplication) {
    let mut count = 0;
    for article in app.articles() {
        for observation in &article.observations {
            let index: usize = observation
                .source_id
                .strip_prefix("source-")
                .unwrap()
                .parse()
                .unwrap();
            assert_eq!(
                observation.observed_at_ms,
                Some(SINCE + 1000 + (index / 100) as u64)
            );
            assert_eq!(observation.published_at_ms, Some(SINCE + 1));
            count += 1;
        }
    }
    assert_eq!(count, 201);
}

#[test]
fn complete_refresh_is_atomic_across_source_batches() {
    let server = Server::start();
    let (wake, wakes) = mpsc::channel();
    let mut owner = ReadOwner::spawn(
        UreqTransport::with_timeout(WAIT),
        Arc::new(move || {
            let _ = wake.send(());
        }),
    )
    .unwrap();
    let client = owner.client();
    let id = client
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    let ReadOutcome::Connected(Ok(connection)) = event(&client, &wakes, id) else {
        panic!("expected a validated connection");
    };
    assert_eq!(connection.sources().count(), 201);
    assert_eq!(server.requests.lock().unwrap().len(), 2);
    server.set_mode(COMPLETE);

    let mut app = FeedApplication::default();
    assert_eq!(
        refresh(&client, &wakes, &mut app, &connection),
        FeedApply::Applied
    );
    server.assert_batches(3);
    assert_batch_updates(&app, false);
    assert_eq!(app.articles().len(), 200);
    let shared = app
        .articles()
        .iter()
        .find(|article| article.canonical_url.as_str() == "https://example.test/shared")
        .unwrap();
    assert_eq!(
        shared
            .observations
            .iter()
            .map(|o| o.source_id.as_str())
            .collect::<Vec<_>>(),
        ["source-000", "source-200"]
    );
    let selected = shared.identity;
    assert!(app.select_visible("", selected));
    let previous = app.articles().to_vec();

    server.set_mode(SECOND_UNAVAILABLE);
    assert_eq!(
        refresh(&client, &wakes, &mut app, &connection),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    server.assert_batches(2);
    assert_eq!(app.articles(), previous);
    assert_batch_updates(&app, false);
    assert_eq!(app.view("").selected().unwrap().identity, selected);
    let view = app.view("");
    let diagnostics = view.diagnostics();
    assert_eq!(diagnostics.len(), 101);
    assert!(diagnostics.iter().any(|d| d.source_id == source_id(100)
        && d.reason == SourceFailureReason::Unverified
        && !d.omitted));
    assert!(diagnostics.iter().any(|d| d.source_id == source_id(200)
        && d.reason == SourceFailureReason::NotRequested
        && !d.omitted));

    server.set_mode(SECOND_PARTIAL);
    assert_eq!(
        refresh(&client, &wakes, &mut app, &connection),
        FeedApply::Retained(FeedFailure::Partial)
    );
    server.assert_batches(2);
    assert_eq!(app.articles(), previous);
    assert_batch_updates(&app, false);
    assert_eq!(app.view("").selected().unwrap().identity, selected);
    assert!(
        app.view("")
            .diagnostics()
            .iter()
            .any(|d| d.source_id == source_id(100)
                && d.reason == SourceFailureReason::Unavailable
                && d.omitted)
    );
    assert!(
        app.view("")
            .diagnostics()
            .iter()
            .any(|d| d.source_id == source_id(200)
                && d.reason == SourceFailureReason::NotRequested
                && !d.omitted)
    );

    server.set_mode(UPDATED);
    assert_eq!(
        refresh(&client, &wakes, &mut app, &connection),
        FeedApply::Applied
    );
    server.assert_batches(3);
    assert_batch_observation_times(&app);
    assert_ne!(app.articles(), previous);
    assert!(app.articles().iter().all(|article| {
        article
            .observations
            .iter()
            .all(|observation| observation.title == "Updated synthetic article")
    }));
    assert_eq!(app.view("").selected().unwrap().identity, selected);
    assert!(app.view("").diagnostics().is_empty());

    server.set_mode(EMPTY);
    assert_eq!(
        refresh(&client, &wakes, &mut app, &connection),
        FeedApply::Applied
    );
    server.assert_batches(3);
    assert!(app.articles().is_empty());
    assert_batch_updates(&app, true);
    assert!(app.view("").selected().is_none());
    assert_eq!(connection.sources().count(), 201);
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
