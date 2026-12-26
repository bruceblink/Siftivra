//! Exercise VNext Feed through the native HTTP adapter using synthetic loopback data.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use siftivra_api::vnext_feed::FeedConnection;
use siftivra_api::vnext_feed::worker::{
    ReadClient, ReadError, ReadEvent, ReadOutcome, ReadOwner, ReadReap,
};
use siftivra_api::{RequestId, UreqTransport};
use siftivra_core::vnext::feed::{
    FeedApplication, FeedApply, FeedFailure, FeedTicket, FeedViewStatus, SourceDiagnostic,
    SourceFailureReason,
};

const WAIT: Duration = Duration::from_secs(5);
const SINCE: u64 = 1_797_000_000_000;
const PENDING_WITHOUT_ERROR: u8 = 4;
const NODE_UNAVAILABLE: u8 = 5;
const NODE: &str = "/api/v1/node";
const CATALOG: &str = "/api/v1/sources";
const BATCH: &str = "/api/v1/sources/batch";

#[path = "vnext_feed_loopback/deadline.rs"]
mod deadline;
#[path = "vnext_feed_loopback/filters.rs"]
mod filters;
#[path = "vnext_feed_loopback/freshness.rs"]
mod freshness;
#[path = "vnext_feed_loopback/new_items.rs"]
mod new_items;
#[path = "vnext_feed_loopback/retry.rs"]
mod retry;
#[path = "vnext_feed_loopback/retry_after.rs"]
mod retry_after;
#[path = "vnext_feed_loopback/session.rs"]
mod session;

#[derive(Debug)]
struct WireRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

struct Gate {
    path: &'static str,
    skip: usize,
    entered: Sender<()>,
    release: Receiver<()>,
}

/// The server accepts only loopback connections. Its thread and any held
/// response are bounded, including when an assertion unwinds the test.
struct Server {
    endpoint: String,
    mode: Arc<AtomicU8>,
    requests: Arc<Mutex<Vec<WireRequest>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Server {
    fn start(node: &'static str, gate: Option<Gate>) -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let mode = Arc::new(AtomicU8::new(0));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let worker_mode = Arc::clone(&mode);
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
                let path = request.path.clone();
                let source_b_only = path == BATCH
                    && serde_json::from_slice::<Value>(&request.body).unwrap()["sources"]
                        == json!(["b"]);
                // Capture the retry response mode before a controlled gate.
                let retry_mode = worker_mode.load(Ordering::Acquire);
                let retry_payload = (path == BATCH && matches!(retry_mode, 12 | 16))
                    .then(|| serde_json::from_slice::<Value>(&request.body).unwrap());
                worker_requests.lock().unwrap().push(request);
                if let Some(gate) = gate
                    .as_mut()
                    .filter(|gate| gate.path == path && gate.skip > 0)
                {
                    gate.skip -= 1;
                } else if gate.as_ref().is_some_and(|gate| gate.path == path) {
                    let gate = gate.take().unwrap();
                    let _ = gate.entered.send(());
                    let _ = gate.release.recv_timeout(WAIT);
                }
                let (status, body) = match path.as_str() {
                    NODE if worker_mode.load(Ordering::Acquire) == NODE_UNAVAILABLE => {
                        (503, json!({"error": "synthetic unavailable"}))
                    }
                    NODE => (200, node_response(node)),
                    CATALOG if matches!(worker_mode.load(Ordering::Acquire), 6 | 7) => (
                        200,
                        filters::catalog_response(node, worker_mode.load(Ordering::Acquire) == 7),
                    ),
                    CATALOG if matches!(worker_mode.load(Ordering::Acquire), 14 | 15) => (
                        200,
                        retry::catalog_response(node, worker_mode.load(Ordering::Acquire)),
                    ),
                    CATALOG => (200, catalog_response(node)),
                    BATCH if retry_after::is_limited(worker_mode.load(Ordering::Acquire)) => {
                        retry_after::response(worker_mode.load(Ordering::Acquire))
                    }
                    BATCH if worker_mode.load(Ordering::Acquire) == 3 => batch_response(3),
                    BATCH if matches!(worker_mode.load(Ordering::Acquire), 17 | 18 | 21 | 22) => {
                        new_items::batch_response(worker_mode.load(Ordering::Acquire))
                    }
                    BATCH if retry_payload.is_some() => (
                        200,
                        retry::batch_response(retry_payload.as_ref().unwrap(), retry_mode == 12),
                    ),
                    BATCH if matches!(worker_mode.load(Ordering::Acquire), 8..=11) => {
                        freshness::batch_response(worker_mode.load(Ordering::Acquire))
                    }
                    BATCH if node == "node-b" => (200, single_batch_response("c")),
                    BATCH if source_b_only => (200, single_batch_response("b")),
                    BATCH => batch_response(worker_mode.load(Ordering::Acquire)),
                    _ => panic!("unexpected local route {path}"),
                };
                let bytes = serde_json::to_vec(&body).unwrap();
                let retry_header = if path == BATCH {
                    retry_after::headers(worker_mode.load(Ordering::Acquire))
                } else {
                    String::new()
                };
                let header = format!(
                    "HTTP/1.1 {status} Fixture\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{retry_header}Connection: close\r\n\r\n",
                    bytes.len()
                );
                // A cancelled request may already have closed its socket.
                let _ = stream
                    .write_all(header.as_bytes())
                    .and_then(|()| stream.write_all(&bytes));
            }
        });
        Self {
            endpoint,
            mode,
            requests,
            stop,
            worker: Some(worker),
        }
    }

    fn paths(&self) -> Vec<String> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| request.path.clone())
            .collect()
    }

    fn assert_wire(&self, sources: &[&str]) {
        let requests = self.requests.lock().unwrap();
        for request in requests.iter() {
            if request.path == BATCH {
                assert_eq!(request.method, "POST");
                let payload: Value = serde_json::from_slice(&request.body).unwrap();
                assert_eq!(payload["sources"], json!(sources));
                assert_eq!(payload["since"], json!(SINCE));
                assert_eq!(payload["limit"], 20);
                assert!(payload.get("column").is_none());
                assert!(payload.get("type").is_none());
                assert!(payload.get("latest").is_none());
            } else {
                assert!(matches!(request.path.as_str(), NODE | CATALOG));
                assert_eq!(request.method, "GET");
                assert!(request.body.is_empty());
            }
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

fn read_request(stream: &mut TcpStream) -> WireRequest {
    let mut header = Vec::new();
    let mut byte = [0];
    while !header.ends_with(b"\r\n\r\n") {
        assert!(header.len() < 16_384, "request headers too large");
        stream.read_exact(&mut byte).expect("read request header");
        header.push(byte[0]);
    }
    let header = String::from_utf8(header).expect("HTTP header");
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
    WireRequest { method, path, body }
}

fn node_response(node: &str) -> Value {
    json!({
        "data": {
            "node": {"id": node, "name": "Synthetic node", "version": "1"},
            "apiBasePath": "/api",
            "endpoints": {"node": NODE, "sources": CATALOG, "sourceBatch": BATCH,
                "articleSearch": "/api/v1/articles/search"}
        },
        "meta": {"generatedAt": SINCE}, "errors": []
    })
}

fn catalog_response(node: &str) -> Value {
    let source = |id: &str, disabled: bool| {
        json!({"id": id, "name": id, "interval": 120, "color": "#123456",
            "type": "normal", "disabled": disabled})
    };
    let (first, second) = if node == "node-b" {
        ("c", "d")
    } else {
        ("a", "b")
    };
    json!({
        "data": {"sources": [source(first, false), source(second, false), source("off", true)],
            "columns": []},
        "meta": {"generatedAt": SINCE, "sourceCount": 3, "disabledCount": 1,
            "redirectCount": 0, "columnCount": 0},
        "errors": []
    })
}

fn single_batch_response(source: &str) -> Value {
    json!({
        "data": [{"id": source, "status": "success", "updatedTime": SINCE,
            "items": [{"id": format!("{source}-1"), "title": "Single source article", "url": format!("https://example.test/{source}"), "pubDate": SINCE + 1}]}],
        "meta": {"generatedAt": SINCE, "requestedSourceCount": 1, "resolvedSourceCount": 1,
            "partial": false, "omittedSourceIds": [], "itemCount": 1, "unfilteredItemCount": 1,
            "filters": {"sourceIds": [source], "columns": [], "types": [], "since": SINCE, "limit": 20}},
        "errors": []
    })
}

fn batch_response(mode: u8) -> (u16, Value) {
    if mode == 3 {
        return (503, json!({"error": "synthetic unavailable"}));
    }
    let row = |id: &str, url: &str| json!({"id": id, "title": "Synthetic article", "url": url, "pubDate": SINCE + 1});
    let source = |id: &str, items: Vec<Value>| {
        let status = if items.is_empty() { "empty" } else { "success" };
        json!({"id": id, "status": status, "updatedTime": SINCE, "items": items})
    };
    let a = if mode == 2 {
        vec![]
    } else {
        vec![
            row("a-shared", "https://example.test/shared"),
            row("same-id", "https://example.test/a"),
        ]
    };
    let b = if mode == 2 {
        vec![]
    } else {
        vec![
            row("b-shared", "https://EXAMPLE.test:443/shared"),
            row("same-id", "https://example.test/b"),
        ]
    };
    let partial = matches!(mode, 1 | PENDING_WITHOUT_ERROR);
    let (data, omitted, errors, count) = if partial {
        // A warm background read can leave a source pending without an error.
        let errors = if mode == 1 {
            json!([{"code": "SOURCE_NOT_FOUND", "sourceId": "b", "message": "synthetic unavailable"}])
        } else {
            json!([])
        };
        (vec![source("a", a)], json!(["b"]), errors, 2)
    } else {
        let count = a.len() + b.len();
        (
            vec![source("a", a), source("b", b)],
            json!([]),
            json!([]),
            count,
        )
    };
    let resolved = data.len();
    (
        200,
        json!({
            "data": data,
            "meta": {"generatedAt": SINCE, "requestedSourceCount": 2, "resolvedSourceCount": resolved,
                "partial": partial, "omittedSourceIds": omitted, "itemCount": count,
                "unfilteredItemCount": count,
                "filters": {"sourceIds": ["a", "b"], "columns": [], "types": [], "since": SINCE, "limit": 20}},
            "errors": errors
        }),
    )
}

fn reader() -> (ReadOwner, ReadClient, Receiver<()>) {
    reader_with_timeout(siftivra_api::DEFAULT_REQUEST_TIMEOUT)
}

fn reader_with_timeout(timeout: Duration) -> (ReadOwner, ReadClient, Receiver<()>) {
    let (wake, wakes) = mpsc::channel();
    let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let _ = wake.send(());
    });
    // Parallel tests share the production registry's two slots. Wait only
    // for admission capacity, with a deadline, and surface every other error.
    let deadline = Instant::now() + WAIT;
    let owner = loop {
        match ReadOwner::spawn_with_timeout(
            UreqTransport::with_timeout(WAIT),
            Arc::clone(&notify),
            timeout,
        ) {
            Ok(owner) => break owner,
            Err(ReadError::Capacity) if Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(2));
            }
            Err(error) => panic!("loopback reader admission failed: {error:?}"),
        }
    };
    let client = owner.client();
    (owner, client, wakes)
}

fn event(client: &ReadClient, wakes: &Receiver<()>, id: RequestId) -> ReadEvent {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(event) = client.poll() {
            assert_eq!(event.request_id, id);
            return event;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("read worker wakes before deadline");
    }
}

fn connect(client: &ReadClient, wakes: &Receiver<()>, server: &Server) -> FeedConnection {
    let id = client
        .connect(server.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    let ReadOutcome::Connected(Ok(connection)) = event(client, wakes, id).outcome else {
        panic!("expected a validated connection");
    };
    connection
}

fn fetch(
    client: &ReadClient,
    wakes: &Receiver<()>,
    app: &mut FeedApplication,
    connection: &FeedConnection,
) -> FeedApply {
    let query = connection
        .query(["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    let ticket = app.start(query).unwrap();
    let id = client.fetch(connection.clone(), ticket.clone()).unwrap();
    apply_event(app, ticket, event(client, wakes, id))
}

fn apply_event(app: &mut FeedApplication, expected: FeedTicket, event: ReadEvent) -> FeedApply {
    let ReadOutcome::Feed { ticket, result } = event.outcome else {
        panic!("expected a feed result");
    };
    assert_eq!(ticket, expected);
    app.apply_prepared_read(&ticket, result, Arc::default())
}

#[test]
fn native_feed_preserves_provenance_and_scope_on_partial_failure_and_empty() {
    let server = Server::start("node-a", None);
    let (mut owner, client, wakes) = reader();
    let connection = connect(&client, &wakes, &server);
    assert_eq!(server.paths(), [NODE, CATALOG]);
    assert_eq!(connection.sources().count(), 3);
    assert!(
        !connection
            .sources()
            .find(|source| source.id == "off")
            .unwrap()
            .selectable()
    );

    let mut app = FeedApplication::default();
    assert_eq!(
        fetch(&client, &wakes, &mut app, &connection),
        FeedApply::Applied
    );
    assert_eq!(app.articles().len(), 3);
    let shared = app
        .articles()
        .iter()
        .find(|article| article.canonical_url.as_str() == "https://example.test/shared")
        .unwrap();
    assert_eq!(shared.observations.len(), 2);
    assert_eq!(shared.observations[0].remote_id, "a-shared");
    assert_eq!(shared.observations[1].remote_id, "b-shared");
    let identity = shared.identity;
    assert!(app.select_visible("b", identity));

    server.mode.store(1, Ordering::Release);
    assert_eq!(
        fetch(&client, &wakes, &mut app, &connection),
        FeedApply::Retained(FeedFailure::Partial)
    );
    assert_eq!(app.articles().len(), 3);
    assert_eq!(app.view("").selected().unwrap().identity, identity);
    assert_eq!(
        app.view("").diagnostics(),
        [SourceDiagnostic {
            source_id: "b".into(),
            reason: SourceFailureReason::Unavailable,
            omitted: true,
        }]
    );

    server.mode.store(PENDING_WITHOUT_ERROR, Ordering::Release);
    assert_eq!(
        fetch(&client, &wakes, &mut app, &connection),
        FeedApply::Retained(FeedFailure::Partial)
    );
    assert_eq!(app.articles().len(), 3);
    assert_eq!(app.view("").selected().unwrap().identity, identity);
    assert_eq!(
        app.view("").diagnostics(),
        [SourceDiagnostic {
            source_id: "b".into(),
            reason: SourceFailureReason::Omitted,
            omitted: true,
        }]
    );

    server.mode.store(3, Ordering::Release);
    assert_eq!(
        fetch(&client, &wakes, &mut app, &connection),
        FeedApply::Retained(FeedFailure::Http(503))
    );
    assert_eq!(app.view("").selected().unwrap().identity, identity);
    assert!(app.view("").diagnostics().is_empty());

    server.mode.store(2, Ordering::Release);
    assert_eq!(
        fetch(&client, &wakes, &mut app, &connection),
        FeedApply::Applied
    );
    assert_eq!(app.view("").status(), FeedViewStatus::Ready { empty: true });
    assert!(app.view("").selected().is_none());
    assert_eq!(connection.sources().count(), 3);
    assert_eq!(
        server.paths(),
        [NODE, CATALOG, BATCH, BATCH, BATCH, BATCH, BATCH]
    );
    server.assert_wire(&["a", "b"]);
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}

#[test]
fn switching_endpoint_drops_a_late_native_response() {
    let (entered, entered_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let first = Server::start(
        "node-a",
        Some(Gate {
            path: BATCH,
            skip: 0,
            entered,
            release: release_rx,
        }),
    );
    let second = Server::start("node-b", None);
    let (mut owner, client, wakes) = reader();
    let first_connection = connect(&client, &wakes, &first);
    let first_query = first_connection
        .query(["a".into(), "b".into()], Some(SINCE), 20)
        .unwrap();
    let mut app = FeedApplication::default();
    let old_ticket = app.start(first_query).unwrap();
    let old_id = client
        .fetch(first_connection.clone(), old_ticket.clone())
        .unwrap();
    entered_rx.recv_timeout(WAIT).expect("first batch entered");
    let new_id = client
        .connect(second.endpoint.clone(), "account".into(), "profile".into())
        .unwrap();
    assert_ne!(old_id, new_id);
    release.send(()).unwrap();
    let ReadOutcome::Connected(Ok(second_connection)) = event(&client, &wakes, new_id).outcome
    else {
        panic!("expected second connection");
    };
    let query = second_connection
        .query(["c".into()], Some(SINCE), 20)
        .unwrap();
    let new_ticket = app.start(query).unwrap();
    assert_eq!(
        app.apply(&old_ticket, Err(FeedFailure::Http(503).into())),
        FeedApply::Rejected
    );
    assert!(app.articles().is_empty());
    // A ticket cannot be sent through a connection from another endpoint.
    let wrong_id = client.fetch(first_connection, new_ticket.clone()).unwrap();
    assert_eq!(
        apply_event(
            &mut app,
            new_ticket.clone(),
            event(&client, &wakes, wrong_id)
        ),
        FeedApply::Retained(FeedFailure::InvalidResponse)
    );
    let new_ticket = app.start(new_ticket.query().clone()).unwrap();
    let id = client.fetch(second_connection, new_ticket.clone()).unwrap();
    assert_eq!(
        apply_event(&mut app, new_ticket, event(&client, &wakes, id)),
        FeedApply::Applied
    );
    assert_eq!(app.articles().len(), 1);
    assert_eq!(first.paths(), [NODE, CATALOG, BATCH]);
    assert_eq!(second.paths(), [NODE, CATALOG, BATCH]);
    first.assert_wire(&["a", "b"]);
    second.assert_wire(&["c"]);
    assert_eq!(owner.reap_until(Instant::now() + WAIT), ReadReap::Reaped);
}
