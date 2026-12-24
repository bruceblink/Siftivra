use std::io::Write;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rune::TextEdit;
use serde_json::{Value, json};
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::reading::{ReadingScope, ReadingStatus};

use super::{read_http_request, source_directory};
use crate::feed::{FIXTURE_REMOTE_BATCH_JSON, FeedStatus};
use crate::state::{State, Workspace};

#[path = "node_scopes/failed_refresh.rs"]
mod failed_refresh;

struct Request {
    path: String,
    body: Value,
}

type Delay = (mpsc::Sender<()>, mpsc::Receiver<()>);

struct Mock {
    url: String,
    mode: Arc<AtomicUsize>,
    requests: Arc<Mutex<Vec<Request>>>,
    delay: Arc<Mutex<Option<Delay>>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
}

impl Mock {
    fn start() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let mode = Arc::new(AtomicUsize::new(0));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let delay = Arc::new(Mutex::new(None::<Delay>));
        let stop = Arc::new(AtomicBool::new(false));
        let (worker_mode, worker_requests, worker_stop, worker_delay) = (
            Arc::clone(&mode),
            Arc::clone(&requests),
            Arc::clone(&stop),
            Arc::clone(&delay),
        );
        let worker = thread::spawn(move || {
            let mut delayed_workers = Vec::new();
            while !worker_stop.load(Ordering::Acquire) {
                let (mut stream, _) = match listener.accept() {
                    Ok(connection) => connection,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(error) => panic!("local mock accept failed: {error}"),
                };
                stream.set_nonblocking(false).unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let raw = read_http_request(&mut stream);
                let text = String::from_utf8(raw).unwrap();
                let path = text.split_whitespace().nth(1).unwrap().to_owned();
                let body = text
                    .split_once("\r\n\r\n")
                    .and_then(|(_, body)| serde_json::from_str(body).ok())
                    .unwrap_or(Value::Null);
                let mode = worker_mode.load(Ordering::Acquire);
                worker_requests.lock().unwrap().push(Request {
                    path: path.clone(),
                    body: body.clone(),
                });
                let route = path.split('?').next().unwrap();
                let (status, response) = if route == "/api/v1/node" && mode == 3 {
                    stream.write_all(b"HTTP/1.1 302 Found\r\nLocation: /redirect-target\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").unwrap();
                    continue;
                } else if matches!(mode, 2 | 3)
                    || (mode == 5 && route != "/api/v1/node")
                    || (mode == 7 && route == "/api/v1/sources/batch")
                {
                    (503, json!({"error": "unavailable"}))
                } else {
                    (200, response(route, mode, &body))
                };
                let delay = if route == "/api/v1/sources/batch" {
                    worker_delay.lock().unwrap().take()
                } else {
                    None
                };
                if let Some((entered, release)) = delay {
                    delayed_workers.push(thread::spawn(move || {
                        let _ = entered.send(());
                        let _ = release.recv_timeout(Duration::from_secs(4));
                        write_response(&mut stream, status, response);
                    }));
                } else {
                    write_response(&mut stream, status, response);
                }
            }
            for worker in delayed_workers {
                let _ = worker.join();
            }
        });
        Self {
            url,
            mode,
            requests,
            delay,
            stop,
            worker: Some(worker),
        }
    }

    fn delay_next_batch(&self) -> (mpsc::Receiver<()>, mpsc::Sender<()>) {
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        *self.delay.lock().unwrap() = Some((entered_tx, release_rx));
        (entered_rx, release_tx)
    }

    fn paths(&self) -> Vec<String> {
        std::mem::take(&mut *self.requests.lock().unwrap())
            .into_iter()
            .map(|request| {
                if request.path.starts_with("/api/v1/sources/batch") {
                    let sources = request.body["sources"].as_array().unwrap();
                    format!("/api/v1/sources/batch:{}", sources[0].as_str().unwrap())
                } else {
                    request.path.split('?').next().unwrap().to_owned()
                }
            })
            .collect()
    }
}

fn write_response(stream: &mut std::net::TcpStream, status: u16, response: Value) {
    let bytes = serde_json::to_vec(&response).unwrap();
    let _ = write!(
        stream,
        "HTTP/1.1 {status} Response\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    let _ = stream.write_all(&bytes);
}

impl Drop for Mock {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn response(path: &str, node: usize, request: &Value) -> Value {
    let (name, source) = match node {
        0 => ("a", "source-a"),
        6 => ("a", "source-b"),
        _ => ("b", "source-b"),
    };
    match path {
        "/api/v1/node" => {
            let mut manifest = json!({
            "data": {
                "node": {"id": format!("node-{name}"), "name": "LatestNews", "version": "1"},
                "apiBasePath": "/api",
                "endpoints": {
                    "node": "/api/v1/node", "sources": "/api/v1/sources",
                    "sourceBatch": "/api/v1/sources/batch",
                    "articleSearch": "/api/v1/articles/search",
                    "articleEvent": "/api/v1/events/{eventId}"
                }
            },
            "meta": {"generatedAt": 1780000000000_u64}, "errors": []
            });
            if node == 5 {
                manifest["data"]["endpoints"]
                    .as_object_mut()
                    .unwrap()
                    .remove("articleEvent");
            }
            manifest
        }
        "/api/v1/sources" => {
            let mut catalog: Value = serde_json::from_slice(&source_directory::catalog()).unwrap();
            if node == 4 {
                catalog["data"]["sources"] = json!([]);
                catalog["meta"]["sourceCount"] = json!(0);
                return catalog;
            }
            catalog["data"]["sources"]
                .as_array_mut()
                .unwrap()
                .truncate(1);
            catalog["data"]["sources"][0]["id"] = json!(source);
            catalog["data"]["sources"][0]["name"] = json!(source);
            catalog["data"]["sources"][0]["title"] = json!(source);
            catalog["meta"]["sourceCount"] = json!(1);
            catalog
        }
        "/api/v1/sources/batch" => {
            let ids = request["sources"].as_array().unwrap();
            if node == 8 {
                return json!({
                    "data": [],
                    "meta": {
                        "generatedAt": 1797735600000_u64, "requestedSourceCount": ids.len(),
                        "resolvedSourceCount": 0, "partial": true, "omittedSourceIds": ids,
                        "itemCount": 0, "unfilteredItemCount": 0,
                        "filters": {"sourceIds": ids, "columns": [], "types": [], "limit": 20}
                    },
                    "errors": [{"code": "SOURCE_ERROR", "sourceId": ids[0], "message": "unavailable"}]
                });
            }
            let mut batch: Value = serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).unwrap();
            batch["data"][0]["id"] = ids[0].clone();
            batch["data"][0]["items"] = json!([{
                "id": "shared-article", "title": format!("Article {name}"),
                "url": "https://example.test/shared", "pubDate": "2026-12-20T02:45:00Z"
            }]);
            batch["meta"]["filters"]["sourceIds"] = json!(ids);
            batch["meta"]["itemCount"] = json!(1);
            batch["meta"]["unfilteredItemCount"] = json!(1);
            batch
        }
        "/api/v1/articles/search" => json!({
            "data": {
                "status": "ok", "searchMode": "fts", "query": "rust",
                "items": [{
                    "articleKey": "shared-article", "canonicalUrl": "https://example.test/shared",
                    "title": format!("Article {name}"), "eventId": "event-1", "sourceIds": [source],
                    "item": {"id": "shared-article", "title": format!("Article {name}"), "url": "https://example.test/shared"}
                }]
            },
            "meta": {"generatedAt": 1780000000000_u64, "itemCount": 1, "sourceId": null, "since": null, "limit": 20},
            "errors": []
        }),
        "/api/v1/events/event-1" => json!({
            "data": {
                "eventId": "event-1", "canonicalEventId": "canonical-event",
                "registeredAt": 1780000000000_u64,
                "items": [{
                    "articleKey": "event-row-1", "canonicalUrl": "https://example.test/event-row-1",
                    "title": format!("Event {name}"), "sourceIds": [source],
                    "item": {"id": "event-row-1", "title": format!("Event {name}"), "url": "https://example.test/event-row-1"}
                }]
            },
            "meta": {"generatedAt": 1780000000000_u64, "itemCount": 1, "limit": 30, "nextCursor": "event-row-1"},
            "errors": []
        }),
        _ => json!({"error": "unexpected route"}),
    }
}

fn settle(state: &mut State) {
    let deadline = Instant::now() + Duration::from_secs(4);
    while state.has_remote_work() {
        state.poll_remote();
        assert!(Instant::now() < deadline, "remote request did not settle");
        thread::sleep(Duration::from_millis(2));
    }
}

fn scope(url: &str, node: &str) -> ReadingScope {
    let identity = RemoteNodeIdentity::new(url, node).unwrap();
    ReadingScope::new(identity.scope_key(), "local", "default").unwrap()
}

#[test]
fn same_address_nodes_keep_catalog_feed_history_and_event_scopes_separate() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/sources"]);
    assert_eq!(state.source_options[0].id, "source-a");

    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(
        mock.paths(),
        ["/api/v1/node", "/api/v1/sources/batch:source-a"]
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.reading_scope, scope(&mock.url, "node-a"));
    assert!(state.set_reading_status("shared-article", ReadingStatus::Saved));

    state.set_workspace(Workspace::History);
    state.begin_history_refresh("rust");
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/articles/search"]);
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(state.reading_scope, scope(&mock.url, "node-a"));
    assert_eq!(state.reading_status("shared-article"), ReadingStatus::Saved);
    state.begin_history_event_refresh("shared-article");
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/events/event-1"]);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);

    mock.mode.store(1, Ordering::Release);
    state.load_next_history_event();
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node"]);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));

    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(
        mock.paths(),
        [
            "/api/v1/node",
            "/api/v1/sources",
            "/api/v1/sources/batch:source-b"
        ]
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.source_options[0].id, "source-b");
    assert_eq!(state.feed_items[0].title, "Article b");
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
    assert_eq!(
        state.reading_status("shared-article"),
        ReadingStatus::Unread
    );

    state.set_workspace(Workspace::History);
    state.begin_history_refresh("rust");
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/articles/search"]);
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
    assert_eq!(
        state.reading_status("shared-article"),
        ReadingStatus::Unread
    );
    state.begin_history_event_refresh("shared-article");
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/events/event-1"]);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
}

#[test]
fn failed_or_redirected_node_discovery_never_requests_business_or_replaces_feed() {
    for mode in [2, 3] {
        let mock = Mock::start();
        let mut state = State {
            remote_base_url: TextEdit::new(mock.url.clone()),
            ..State::default()
        };
        state.begin_source_discovery();
        settle(&mut state);
        state.begin_remote_refresh();
        settle(&mut state);
        let items = state.feed_items.clone();
        let sources = state.source_options.clone();
        let scope = state.reading_scope.clone();
        mock.paths();
        mock.mode.store(mode, Ordering::Release);

        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(mock.paths(), ["/api/v1/node"]);
        assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        assert_eq!(state.feed_items, items);
        assert_eq!(state.source_options, sources);
        assert_eq!(state.reading_scope, scope);

        state.begin_source_discovery();
        settle(&mut state);
        assert_eq!(mock.paths(), ["/api/v1/node"]);
        assert!(matches!(state.status, FeedStatus::RemoteSourcesError(_)));
        state.set_workspace(Workspace::History);
        state.begin_history_refresh("rust");
        settle(&mut state);
        assert_eq!(mock.paths(), ["/api/v1/node"]);
        assert!(matches!(state.status, FeedStatus::HistoryError(_)));
    }
}

#[test]
fn late_feed_from_previous_node_cannot_replace_the_new_node() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    mock.paths();

    let (entered, release) = mock.delay_next_batch();
    state.begin_remote_refresh();
    entered.recv_timeout(Duration::from_secs(3)).unwrap();
    mock.mode.store(1, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
    let items = state.feed_items.clone();
    let sources = state.source_options.clone();
    assert_eq!(items[0].title, "Article b");
    assert_eq!(
        mock.paths(),
        [
            "/api/v1/node",
            "/api/v1/sources/batch:source-a",
            "/api/v1/node",
            "/api/v1/sources",
            "/api/v1/sources/batch:source-b"
        ]
    );

    release.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while state.active_remote_worker_count() != 0 {
        state.poll_remote();
        assert!(Instant::now() < deadline, "old node worker did not exit");
        thread::sleep(Duration::from_millis(2));
    }
    state.poll_remote();
    assert_eq!(state.feed_items, items);
    assert_eq!(state.source_options, sources);
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(mock.paths().is_empty());
}

#[test]
fn switching_to_an_empty_node_does_not_reuse_the_old_directory() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(!state.feed_items.is_empty());
    assert_eq!(state.source_options[0].id, "source-a");
    mock.paths();

    mock.mode.store(4, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/sources"]);
    assert_eq!(state.status, FeedStatus::RemoteNoSources);
    assert!(state.source_options.is_empty());
    assert!(state.feed_items.is_empty());
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
}

#[test]
fn refreshed_catalog_does_not_hide_the_previous_feed_when_its_source_disappears() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    state.select_source("source-a");
    let previous = state.feed_items.clone();
    assert!(!previous.is_empty());
    mock.paths();

    mock.mode.store(6, Ordering::Release);
    state.begin_source_discovery();
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/sources"]);
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    assert_eq!(state.source_options.len(), 1);
    assert_eq!(state.source_options[0].id, "source-b");
    assert_eq!(state.feed_items, previous);
    assert_eq!(state.selected_source, crate::feed::ALL_SOURCES);
    assert_eq!(
        crate::ui::filtered_items_for_state(&state).len(),
        previous.len()
    );

    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(
        mock.paths(),
        ["/api/v1/node", "/api/v1/sources/batch:source-b"]
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(
        state.feed_items[0]
            .source_ids
            .iter()
            .next()
            .map(String::as_str),
        Some("source-b")
    );
}

#[test]
fn cached_history_on_node_without_events_does_not_expose_old_event_links() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        workspace: Workspace::History,
        ..State::default()
    };
    state.begin_history_refresh("rust");
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(
        state.history_event_id_for_article("shared-article"),
        Some("event-1")
    );
    mock.paths();

    mock.mode.store(5, Ordering::Release);
    state.begin_history_refresh("rust");
    settle(&mut state);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/articles/search"]);
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));
    let attempt = state.history_cache_attempt.as_ref().unwrap().clone();
    let payload =
        serde_json::to_vec(&response("/api/v1/articles/search", 1, &Value::Null)).unwrap();
    let cached = crate::feed::history_result_from_payload(&attempt.request, &payload).unwrap();
    assert_eq!(
        cached.event_ids.get("shared-article").map(String::as_str),
        Some("event-1")
    );
    assert!(state.apply_cached_history_snapshot(
        attempt.ticket,
        mock.url.clone(),
        attempt.request,
        1_780_000_000_000,
        cached,
        1_780_000_000_001,
    ));
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
    assert_eq!(state.history_event_id_for_article("shared-article"), None);
    state.begin_history_event_refresh("shared-article");
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert!(mock.paths().is_empty());
}
