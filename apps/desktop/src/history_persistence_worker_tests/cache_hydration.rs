use super::*;
use siftivra_storage::Storage;

#[test]
fn persisted_history_filters_have_separate_cache_scopes() {
    let database = TempDatabase::new();
    let mut persistence = HistoryPersistence::open(&database.path).unwrap();
    let mut request = request("rust");
    request.source_id = Some("history-source".into());
    request.since = Some(serde_json::json!("2025-01-01"));
    request.limit = 7;
    let mut payload: serde_json::Value = serde_json::from_slice(HISTORY_SEARCH_JSON).unwrap();
    payload["meta"]["sourceId"] = serde_json::json!("history-source");
    payload["meta"]["since"] = serde_json::json!(1_735_689_600_000_u64);
    payload["meta"]["limit"] = serde_json::json!(7);
    payload["data"]["items"][0]["publishedAt"] = serde_json::json!(1_780_000_000_000_u64);
    let payload = serde_json::to_vec(&payload).unwrap();
    persistence
        .save(
            "https://fixture.test",
            &request,
            1_780_000_000_000,
            &payload,
        )
        .unwrap();
    assert!(
        persistence
            .hydrate("https://fixture.test", &request)
            .unwrap()
            .is_some()
    );
    let mut source = request.clone();
    source.source_id = Some("other-source".into());
    let mut since = request.clone();
    since.since = Some(serde_json::json!("2025-02-01"));
    let mut limit = request.clone();
    limit.limit = 8;
    for other in [source, since, limit] {
        assert!(
            persistence
                .hydrate("https://fixture.test", &other)
                .unwrap()
                .is_none()
        );
    }
    assert!(
        persistence
            .hydrate("https://other.test", &request)
            .unwrap()
            .is_none()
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
    let expected_ticket = ticket();
    reopened
        .try_hydrate(
            expected_ticket,
            "https://fixture.test".to_owned(),
            request("rust"),
        )
        .expect("history hydration should be queued");
    match wait_event(&reopened) {
        Event::Hydrated {
            ticket,
            base_url,
            request,
            fetched_at_ms,
            result,
        } => {
            assert_eq!(ticket, expected_ticket);
            assert_eq!(base_url, "https://fixture.test");
            assert_eq!(request.query, "rust");
            assert_eq!(fetched_at_ms, 1_780_000_000_000);
            assert_eq!(
                result
                    .expect("worker validates and maps cached response")
                    .items[0]
                    .id,
                "history-1"
            );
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
    for query in ["cargo", "rust"] {
        worker
            .try_hydrate(ticket(), "https://fixture.test".to_owned(), request(query))
            .expect("query hydration should be queued");
        match wait_event(&worker) {
            Event::Hydrated {
                request, result, ..
            } => {
                assert_eq!(request.query, query);
                assert_eq!(
                    result.expect("cached query validates").items[0].id,
                    "history-1"
                );
            }
            other => panic!("unexpected history worker event: {}", event_name(&other)),
        }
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
        ("https://second.example.test", second_payload),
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

    for (base_url, expected_url) in [
        (
            "https://first.example.test",
            "https://example.test/history-1",
        ),
        (
            "https://second.example.test",
            "https://example.test/history-2",
        ),
    ] {
        let expected_ticket = ticket();
        worker
            .try_hydrate(expected_ticket, base_url.to_owned(), request("rust"))
            .expect("history hydration should be queued");
        match wait_event(&worker) {
            Event::Hydrated {
                ticket,
                base_url: hydrated_base_url,
                result,
                ..
            } => {
                assert_eq!(ticket, expected_ticket);
                assert_eq!(hydrated_base_url, base_url);
                assert_eq!(
                    result.expect("history payload validates").items[0].url,
                    expected_url
                );
            }
            other => panic!("unexpected history worker event: {}", event_name(&other)),
        }
    }
}

#[test]
fn worker_reports_corrupt_cached_history_with_its_request_ticket() {
    let database = TempDatabase::new();
    let scope = history_scope("https://fixture.test", &request("rust"))
        .expect("history cache scope should be valid");
    let mut storage = Storage::open(&database.path).expect("open storage");
    storage
        .put_history_search_snapshot(&scope, 1_780_000_000_000, b"not JSON", true)
        .expect("storage keeps the opaque cache payload");
    drop(storage);

    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);
    let expected_ticket = ticket();
    worker
        .try_hydrate(
            expected_ticket,
            "https://fixture.test".to_owned(),
            request("rust"),
        )
        .expect("history hydration should be queued");
    match wait_event(&worker) {
        Event::Hydrated { ticket, result, .. } => {
            assert_eq!(ticket, expected_ticket);
            match result {
                Err(error) => assert!(error.contains("invalid JSON")),
                Ok(_) => panic!("corrupt cached history must be rejected"),
            }
        }
        other => panic!("unexpected history worker event: {}", event_name(&other)),
    }
}

fn empty_history_payload(generated_at_ms: i64) -> Vec<u8> {
    let mut payload: serde_json::Value =
        serde_json::from_slice(HISTORY_SEARCH_JSON).expect("history fixture is valid JSON");
    payload["data"]["items"] = serde_json::json!([]);
    payload["meta"]["itemCount"] = serde_json::json!(0);
    payload["meta"]["generatedAt"] = serde_json::json!(generated_at_ms);
    serde_json::to_vec(&payload).expect("empty history payload serializes")
}

#[test]
fn explicit_starting_persistence_keeps_success_until_history_worker_is_ready() {
    let database = TempDatabase::new();
    let first_payload = empty_history_payload(1_780_000_000_000);
    let latest_payload = empty_history_payload(1_780_000_000_001);
    let notify = notify();
    let snapshot = HistorySnapshotWrite {
        base_url: "https://fixture.test".to_owned(),
        request: request("rust"),
        payload: first_payload,
        fetched_at_ms: 1_780_000_000_000,
    };
    let mut state = State {
        persistence_path: Some(database.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        remote_base_url: TextEdit::new("https://fixture.test"),
        workspace: Workspace::History,
        ..State::default()
    };
    assert!(state.start_persistence_workers(database.path.clone(), notify));
    assert_eq!(state.persistence_state, PersistenceState::Starting);
    assert!(state.history_persistence.is_none());

    state.begin_history_refresh_with_snapshot("rust", move |_, _| {
        Ok(HistorySearchResult {
            search_mode: None,
            items: Vec::new(),
            event_ids: std::collections::BTreeMap::new(),
            snapshot: Some(snapshot),
            dropped_rows: 0,
        })
    });
    for _ in 0..200 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert!(state.feed_items.is_empty());
    assert!(state.history_pending_snapshot.is_some());

    let latest_snapshot = HistorySnapshotWrite {
        base_url: "https://fixture.test".to_owned(),
        request: request("rust"),
        payload: latest_payload.clone(),
        fetched_at_ms: 1_780_000_000_001,
    };
    state.begin_history_refresh_with_snapshot("rust", move |_, _| {
        Ok(HistorySearchResult {
            search_mode: None,
            items: Vec::new(),
            event_ids: std::collections::BTreeMap::new(),
            snapshot: Some(latest_snapshot),
            dropped_rows: 0,
        })
    });
    for _ in 0..200 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(
        state
            .history_pending_snapshot
            .as_ref()
            .map(|snapshot| snapshot.payload.as_slice()),
        Some(latest_payload.as_slice())
    );

    for _ in 0..400 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.history_persistence_ready && state.history_pending_snapshot.is_none() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(state.history_persistence_ready);
    assert!(state.history_pending_snapshot.is_none());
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
    let persistence = HistoryPersistence::open(&database.path).expect("reopen final storage");
    assert_eq!(
        persistence
            .hydrate("https://fixture.test", &request("rust"))
            .expect("final empty history snapshot is valid")
            .as_deref(),
        Some(latest_payload.as_slice())
    );
    assert!(state.history_pending_snapshot.is_none());

    let mut session_only = State::default();
    session_only.persist_history_snapshot(HistorySnapshotWrite {
        base_url: "https://fixture.test".to_owned(),
        request: request("rust"),
        payload: latest_payload,
        fetched_at_ms: 1_780_000_000_001,
    });
    assert!(session_only.history_pending_snapshot.is_none());
}
