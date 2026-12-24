use super::*;
use siftivra_api::RemoteNodeIdentity;

use crate::history_persistence::HistoryCacheLocation;

fn node(id: &str) -> HistoryCacheLocation {
    RemoteNodeIdentity::new("https://fixture.test", id)
        .unwrap()
        .into()
}

fn second_payload() -> Vec<u8> {
    String::from_utf8(HISTORY_SEARCH_JSON.to_vec())
        .unwrap()
        .replace("history-1", "history-2")
        .into_bytes()
}

#[test]
fn node_scopes_do_not_read_or_modify_legacy_history_at_the_same_address() {
    let database = TempDatabase::new();
    let legacy = HistoryCacheLocation::Legacy("https://fixture.test".to_owned());
    let a = node("node-a");
    let b = node("node-b");
    let request = request("rust");
    let second = second_payload();

    // Seed the exact pre-node schema key independently of the new adapter.
    let legacy_scope =
        siftivra_storage::HistorySearchScope::new(siftivra_storage::HistorySearchScopeInput::new(
            "desktop",
            "https://fixture.test",
            "local",
            "default",
            "rust",
            20,
        ))
        .unwrap();
    let mut storage = siftivra_storage::Storage::open(&database.path).unwrap();
    storage
        .put_history_search_snapshot(&legacy_scope, 10, HISTORY_SEARCH_JSON, true)
        .unwrap();
    drop(storage);

    let mut persistence = HistoryPersistence::open(&database.path).unwrap();
    assert!(
        persistence
            .hydrate_with_timestamp(&a, &request)
            .unwrap()
            .is_none()
    );
    assert!(
        persistence
            .hydrate_with_timestamp(&b, &request)
            .unwrap()
            .is_none()
    );
    persistence.save(&a, &request, 20, &second).unwrap();
    assert!(
        persistence
            .hydrate_with_timestamp(&b, &request)
            .unwrap()
            .is_none()
    );
    persistence
        .save(&b, &request, 30, HISTORY_SEARCH_JSON)
        .unwrap();
    drop(persistence);

    let reopened = HistoryPersistence::open(&database.path).unwrap();
    for (location, timestamp, expected) in [
        (&legacy, 10, HISTORY_SEARCH_JSON),
        (&a, 20, second.as_slice()),
        (&b, 30, HISTORY_SEARCH_JSON),
    ] {
        let (actual_time, payload) = reopened
            .hydrate_with_timestamp(location, &request)
            .unwrap()
            .unwrap();
        assert_eq!(actual_time, timestamp);
        assert_eq!(payload, expected);
    }
    drop(reopened);
    let storage = siftivra_storage::Storage::open(&database.path).unwrap();
    let legacy_row = storage
        .get_history_search_snapshot(&legacy_scope)
        .unwrap()
        .unwrap();
    assert_eq!(legacy_row.fetched_at_ms, 10);
    assert_eq!(legacy_row.payload, HISTORY_SEARCH_JSON);
}

#[test]
fn worker_preserves_node_identity_across_save_and_reopen() {
    let database = TempDatabase::new();
    let worker = history_persistence_worker::spawn(database.path.clone(), notify(), 0);
    wait_ready(&worker);
    let a = node("node-a");
    let b = node("node-b");
    for (location, payload) in [
        (a.clone(), HISTORY_SEARCH_JSON.to_vec()),
        (b.clone(), second_payload()),
    ] {
        worker
            .try_save(location, request("rust"), 10, payload)
            .unwrap();
        assert!(matches!(wait_event(&worker), Event::WriteApplied));
    }
    worker.try_stop().unwrap();
    assert!(matches!(wait_event(&worker), Event::Stopped));
    drop(worker);

    let reopened = history_persistence_worker::spawn(database.path.clone(), notify(), 1);
    wait_ready(&reopened);
    for (location, expected_id) in [(a, "history-1"), (b, "history-2")] {
        let expected_ticket = ticket();
        reopened
            .try_hydrate(expected_ticket, location.clone(), request("rust"))
            .unwrap();
        match wait_event(&reopened) {
            Event::Hydrated {
                ticket,
                location: actual,
                result,
                ..
            } => {
                assert_eq!(ticket, expected_ticket);
                assert_eq!(actual, location);
                assert_eq!(result.unwrap().items[0].id, expected_id);
            }
            other => panic!("unexpected event: {}", event_name(&other)),
        }
    }
    reopened.try_stop().unwrap();
    assert!(matches!(wait_event(&reopened), Event::Stopped));
}
