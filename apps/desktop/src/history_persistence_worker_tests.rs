use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rune::TextEdit;
use siftivra_api::ArticleSearchRequest;
use siftivra_core::feed::FeedItem;

use crate::feed::{FeedStatus, HistorySearchResult, HistorySnapshotWrite};
use crate::history_persistence::{HistoryPersistence, history_scope};
use crate::history_persistence_worker::{self, Event};
use crate::state::{PersistenceState, State, Workspace};

static TEMP_DATABASE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

const HISTORY_SEARCH_JSON: &[u8] = br#"{
    "data": {
        "status": "ok",
        "searchMode": "fts",
        "query": "rust",
        "items": [{
            "articleKey": "history-1",
            "canonicalUrl": "https://example.test/history-1",
            "title": "History article",
            "sourceIds": ["history-source"],
            "item": {
                "id": "history-item",
                "title": "History article",
                "url": "https://example.test/history-1"
            }
        }]
    },
    "meta": {
        "generatedAt": 1780000000000,
        "itemCount": 1,
        "sourceId": null,
        "since": null,
        "limit": 20
    },
    "errors": []
}"#;

struct TempDatabase {
    path: PathBuf,
}

impl TempDatabase {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let process = std::process::id();
        loop {
            let sequence = TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "siftivra-history-worker-{process}-{timestamp}-{sequence}.sqlite"
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    drop(file);
                    return Self { path };
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary history database: {error}"),
            }
        }
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.path.with_extension("sqlite-shm"));
    }
}

fn notify() -> history_persistence_worker::Notify {
    Arc::new(|| {})
}

fn request(query: &str) -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: query.to_owned(),
        source_id: None,
        since: None,
        limit: 20,
    }
}

fn payload_for(query: &str) -> Vec<u8> {
    String::from_utf8(HISTORY_SEARCH_JSON.to_vec())
        .expect("history fixture is utf8")
        .replace("\"query\": \"rust\"", &format!("\"query\": \"{query}\""))
        .into_bytes()
}

fn payload_with_event_id() -> Vec<u8> {
    let mut payload: serde_json::Value =
        serde_json::from_slice(HISTORY_SEARCH_JSON).expect("history fixture is valid JSON");
    payload["data"]["items"][0]["eventId"] = serde_json::json!("event-1");
    serde_json::to_vec(&payload).expect("history event fixture serializes")
}

fn history_item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        format!("History {id}"),
        format!("https://example.test/{id}"),
        "2026-12-20T03:00:00Z",
        "history-source",
    )
}

fn wait_event(handle: &history_persistence_worker::Handle) -> Event {
    for _ in 0..200 {
        if let Some(event) = handle.try_event() {
            return event.event;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("history persistence worker did not publish an event")
}

fn wait_ready(handle: &history_persistence_worker::Handle) {
    assert!(matches!(wait_event(handle), Event::Ready));
}

#[test]
fn default_state_does_not_start_history_persistence_worker() {
    let state = State::default();
    assert!(state.history_persistence.is_none());
    assert_eq!(state.persistence_state, PersistenceState::SessionOnly);
}

#[test]
fn setup_keeps_existing_history_worker_until_quiesced() {
    let first_database = TempDatabase::new();
    let second_database = TempDatabase::new();
    let mut state = State::default();
    state.setup_history_persistence(first_database.path.clone(), notify());
    let generation = state
        .history_persistence
        .as_ref()
        .expect("history worker")
        .generation();

    state.setup_history_persistence(second_database.path.clone(), notify());
    assert_eq!(
        state
            .history_persistence
            .as_ref()
            .expect("existing history worker")
            .generation(),
        generation
    );
    let worker = state.history_persistence.as_ref().expect("history worker");
    wait_ready(worker);
    worker
        .try_save(
            "https://fixture.test".to_owned(),
            request("rust"),
            1_780_000_000_000,
            HISTORY_SEARCH_JSON.to_vec(),
        )
        .expect("existing worker accepts writes");
    assert!(matches!(wait_event(worker), Event::WriteApplied));
    let persistence = HistoryPersistence::open(&first_database.path)
        .expect("existing worker database remains active");
    assert!(
        persistence
            .hydrate("https://fixture.test", &request("rust"))
            .expect("hydrate existing worker database")
            .is_some()
    );
}

#[test]
fn worker_saves_and_hydrates_validated_snapshot_after_reopen() {
    let database = TempDatabase::new();
    let first = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&first);
    first
        .try_save(
            "https://fixture.test".to_owned(),
            request("rust"),
            1_780_000_000_000,
            HISTORY_SEARCH_JSON.to_vec(),
        )
        .expect("valid history snapshot should be queued");
    assert!(matches!(wait_event(&first), Event::WriteApplied));
    drop(first);

    let reopened = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&reopened);
    reopened
        .try_hydrate("https://fixture.test".to_owned(), request("rust"))
        .expect("history hydration should be queued");
    match wait_event(&reopened) {
        Event::Hydrated {
            base_url,
            request,
            payload,
        } => {
            assert_eq!(base_url, "https://fixture.test");
            assert_eq!(request.query, "rust");
            assert_eq!(payload, HISTORY_SEARCH_JSON);
        }
        other => panic!("unexpected history worker event: {}", event_name(&other)),
    }
}

#[test]
fn worker_keeps_queries_isolated() {
    let database = TempDatabase::new();
    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);
    for (query, payload) in [
        ("rust", payload_for("rust")),
        ("cargo", payload_for("cargo")),
    ] {
        worker
            .try_save(
                "https://fixture.test".to_owned(),
                request(query),
                1_780_000_000_000,
                payload,
            )
            .expect("history snapshot should be queued");
        assert!(matches!(wait_event(&worker), Event::WriteApplied));
    }
    worker
        .try_hydrate("https://fixture.test".to_owned(), request("cargo"))
        .expect("cargo hydration should be queued");
    match wait_event(&worker) {
        Event::Hydrated {
            request, payload, ..
        } => {
            assert_eq!(request.query, "cargo");
            assert!(
                String::from_utf8(payload)
                    .expect("payload is utf8")
                    .contains("\"query\": \"cargo\"")
            );
        }
        other => panic!("unexpected history worker event: {}", event_name(&other)),
    }
    worker
        .try_hydrate("https://fixture.test".to_owned(), request("rust"))
        .expect("rust hydration should be queued");
    match wait_event(&worker) {
        Event::Hydrated {
            request, payload, ..
        } => {
            assert_eq!(request.query, "rust");
            assert!(
                String::from_utf8(payload)
                    .expect("payload is utf8")
                    .contains("\"query\": \"rust\"")
            );
        }
        other => panic!("unexpected history worker event: {}", event_name(&other)),
    }
}

#[test]
fn worker_keeps_base_urls_isolated() {
    let database = TempDatabase::new();
    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);
    let second_payload = String::from_utf8(HISTORY_SEARCH_JSON.to_vec())
        .expect("history fixture is utf8")
        .replace("history-1", "history-2")
        .into_bytes();
    for (base_url, payload) in [
        ("https://first.example.test", HISTORY_SEARCH_JSON.to_vec()),
        ("https://second.example.test", second_payload.clone()),
    ] {
        worker
            .try_save(
                base_url.to_owned(),
                request("rust"),
                1_780_000_000_000,
                payload,
            )
            .expect("history snapshot should be queued");
        assert!(matches!(wait_event(&worker), Event::WriteApplied));
    }

    for (base_url, expected_payload) in [
        ("https://first.example.test", HISTORY_SEARCH_JSON.to_vec()),
        ("https://second.example.test", second_payload),
    ] {
        worker
            .try_hydrate(base_url.to_owned(), request("rust"))
            .expect("history hydration should be queued");
        match wait_event(&worker) {
            Event::Hydrated {
                base_url: hydrated_base_url,
                payload,
                ..
            } => {
                assert_eq!(hydrated_base_url, base_url);
                assert_eq!(payload, expected_payload);
            }
            other => panic!("unexpected history worker event: {}", event_name(&other)),
        }
    }
}

#[test]
fn invalid_payload_is_visible_and_not_persisted() {
    let database = TempDatabase::new();
    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);
    worker
        .try_save(
            "https://fixture.test".to_owned(),
            request("rust"),
            1_780_000_000_000,
            b"{}".to_vec(),
        )
        .expect("invalid payload command should be queued");
    match wait_event(&worker) {
        Event::Error(error) => assert!(error.contains("payload is invalid")),
        other => panic!("unexpected history worker event: {}", event_name(&other)),
    }
    worker
        .try_hydrate("https://fixture.test".to_owned(), request("rust"))
        .expect("empty hydration should be queued");
    for _ in 0..100 {
        if let Some(event) = worker.try_event() {
            panic!(
                "unexpected event after invalid snapshot: {}",
                event_name(&event.event)
            );
        }
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn worker_stop_drains_writes_and_rejects_follow_up_commands() {
    let database = TempDatabase::new();
    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);

    worker
        .try_save(
            "https://fixture.test".to_owned(),
            request("rust"),
            1_780_000_000_000,
            HISTORY_SEARCH_JSON.to_vec(),
        )
        .expect("write should be queued before stop");
    assert_eq!(worker.try_stop(), Ok(()));
    assert_eq!(
        worker.try_save(
            "https://fixture.test".to_owned(),
            request("after-stop"),
            1_780_000_000_000,
            payload_for("after-stop"),
        ),
        Err(crate::history_persistence_worker::SendError::WorkerStopped)
    );

    assert!(matches!(wait_event(&worker), Event::WriteApplied));
    assert!(matches!(wait_event(&worker), Event::Stopped));
    assert_eq!(
        worker.try_stop(),
        Err(crate::history_persistence_worker::SendError::WorkerStopped)
    );
}

#[test]
fn history_scope_contains_source_and_since_identity() {
    let mut first = request("rust");
    first.source_id = Some("hackernews".to_owned());
    first.since = Some(serde_json::json!(1_780_000_000_u64));
    let second = request("rust");
    let first_scope = history_scope("https://fixture.test", &first).expect("valid scope");
    let second_scope = history_scope("https://fixture.test", &second).expect("valid scope");
    assert_ne!(first_scope, second_scope);
}

#[test]
fn adapter_rejects_invalid_payload_without_storage_mutation() {
    let database = TempDatabase::new();
    let mut persistence = HistoryPersistence::open(&database.path).expect("open history storage");
    let error = persistence
        .save(
            "https://fixture.test",
            &request("rust"),
            1_780_000_000_000,
            b"{}",
        )
        .expect_err("invalid payload must fail closed");
    assert!(matches!(
        error,
        crate::history_persistence::HistoryPersistenceError::InvalidPayload
    ));
    let scope = history_scope("https://fixture.test", &request("rust")).unwrap();
    let storage = siftivra_storage::Storage::open(&database.path).unwrap();
    assert!(
        storage
            .get_history_search_snapshot(&scope)
            .unwrap()
            .is_none()
    );
}

#[test]
fn explicit_setup_hydrates_history_without_using_the_ui_thread_for_storage() {
    let database = TempDatabase::new();
    let payload = payload_with_event_id();
    {
        let mut persistence = HistoryPersistence::open(&database.path).expect("open storage");
        persistence
            .save(
                "https://fixture.test",
                &request("rust"),
                1_780_000_000_000,
                &payload,
            )
            .expect("save history snapshot");
    }
    let mut state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryLoading,
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.setup_history_persistence(database.path.clone(), notify());
    for _ in 0..200 {
        state.poll_history_persistence();
        if state.feed_items.iter().any(|item| item.id == "history-1") {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.status, FeedStatus::HistoryLoading);
    assert_eq!(state.feed_items[0].id, "history-1");
    assert_eq!(
        state.history_event_ids.get("history-1").map(String::as_str),
        Some("event-1")
    );
}

#[test]
fn retry_persistence_starts_history_worker_and_reopens_snapshot() {
    let database = TempDatabase::new();
    let reading_notify = Arc::new(|| {}) as crate::reading_persistence_worker::Notify;
    let invalid_path = std::env::temp_dir();
    let mut state = State {
        persistence_path: Some(invalid_path.clone()),
        persistence_notify: Some(Arc::clone(&reading_notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(invalid_path, reading_notify));

    for _ in 0..200 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_state == PersistenceState::Unavailable
            && state.persistence_workers_quiesced()
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.persistence_state, PersistenceState::Unavailable);
    assert!(state.persistence_workers_quiesced());

    state.persistence_path = Some(database.path.clone());
    assert!(state.retry_persistence());
    for _ in 0..400 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_state == PersistenceState::Ready {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.persistence_state, PersistenceState::Ready);
    assert!(state.history_persistence_enabled);
    assert!(state.history_persistence.is_some());

    state.persist_history_snapshot(HistorySnapshotWrite {
        base_url: "https://fixture.test".to_owned(),
        request: request("rust"),
        payload: HISTORY_SEARCH_JSON.to_vec(),
        fetched_at_ms: 1_780_000_000_000,
    });
    state.rollover_persistence_session();
    for _ in 0..400 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_workers_quiesced() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(state.persistence_workers_quiesced());

    let persistence = HistoryPersistence::open(&database.path).expect("reopen history storage");
    assert_eq!(
        persistence
            .hydrate("https://fixture.test", &request("rust"))
            .expect("hydrate retried history snapshot")
            .as_deref(),
        Some(HISTORY_SEARCH_JSON)
    );
}

#[test]
fn history_rollover_fences_old_generation_events_and_quiesces_worker() {
    let database = TempDatabase::new();
    {
        let mut persistence = HistoryPersistence::open(&database.path).expect("open storage");
        persistence
            .save(
                "https://fixture.test",
                &request("rust"),
                1_780_000_000_000,
                HISTORY_SEARCH_JSON,
            )
            .expect("save history snapshot");
    }
    let mut state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryLoading,
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.setup_history_persistence(database.path.clone(), notify());
    assert_eq!(state.persistence_generation, 0);
    assert_eq!(state.rollover_persistence_session(), 1);

    for _ in 0..200 {
        state.poll_history_persistence();
        if state.persistence_workers_quiesced() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(state.persistence_workers_quiesced());
    assert_eq!(state.persistence_generation, 1);
    assert!(state.feed_items.is_empty());
    assert!(!state.history_persistence_enabled);
}

#[test]
fn opted_in_state_writes_successful_history_search_through_worker() {
    let database = TempDatabase::new();
    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);
    let mut state = State {
        history_persistence: Some(worker),
        history_persistence_enabled: true,
        remote_base_url: TextEdit::new("https://fixture.test"),
        workspace: Workspace::History,
        ..State::default()
    };
    let snapshot = HistorySnapshotWrite {
        base_url: "https://fixture.test".to_owned(),
        request: request("rust"),
        payload: HISTORY_SEARCH_JSON.to_vec(),
        fetched_at_ms: 1_780_000_000_000,
    };
    state.begin_history_refresh_with_snapshot("rust", move |_, _| {
        Ok(HistorySearchResult {
            items: vec![history_item("history-state")],
            event_ids: std::collections::BTreeMap::new(),
            snapshot: Some(snapshot),
        })
    });
    for _ in 0..200 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    let worker = state.history_persistence.as_ref().expect("history worker");
    assert!(matches!(wait_event(worker), Event::WriteApplied));
    drop(state);

    let persistence = HistoryPersistence::open(&database.path).expect("reopen storage");
    let hydrated = persistence
        .hydrate("https://fixture.test", &request("rust"))
        .expect("hydrate persisted history")
        .expect("history snapshot is persisted");
    assert_eq!(hydrated, HISTORY_SEARCH_JSON);
}

fn event_name(event: &Event) -> &'static str {
    match event {
        Event::Hydrated { .. } => "hydrated",
        Event::Ready => "ready",
        Event::WriteApplied => "write-applied",
        Event::Stopped => "stopped",
        Event::Error(_) => "error",
    }
}
