use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use siftivra_api::ArticleSearchRequest;

use super::{EVENT_CAPACITY, SendError, spawn};
use crate::history_persistence::HistoryPersistence;
use crate::persistence_lifecycle::wait_for_joins;
use crate::reading_persistence_worker_tests::TempDatabase;

const PAYLOAD: &[u8] = br#"{
    "data": {
        "status": "ok", "searchMode": "fts", "query": "rust",
        "items": [{
            "articleKey": "history-1", "canonicalUrl": "https://example.test/history-1",
            "title": "History article", "sourceIds": ["history-source"],
            "item": {"id": "history-item", "title": "History article",
                     "url": "https://example.test/history-1"}
        }]
    },
    "meta": {"generatedAt": 1780000000000, "itemCount": 1,
             "sourceId": null, "since": null, "limit": 20},
    "errors": []
}"#;

fn request() -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: "rust".to_owned(),
        source_id: None,
        since: None,
        limit: 20,
    }
}

#[test]
fn full_result_queue_unblocks_on_shutdown_and_drains_accepted_saves() {
    let database = TempDatabase::new();
    let notifications = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&notifications);
    let worker = spawn(
        database.path.clone(),
        Arc::new(move || {
            observed.fetch_add(1, Ordering::Release);
        }),
        0,
    );
    let deadline = Instant::now() + Duration::from_secs(5);
    for index in 0..=EVENT_CAPACITY {
        loop {
            match worker.try_save(
                "https://fixture.test".to_owned(),
                request(),
                1_780_000_000_000 + index as i64,
                PAYLOAD.to_vec(),
            ) {
                Ok(()) => break,
                Err(SendError::QueueFull) if Instant::now() < deadline => std::thread::yield_now(),
                Err(error) => panic!("history command not accepted: {error:?}"),
            }
        }
    }
    while notifications.load(Ordering::Acquire) < EVENT_CAPACITY {
        assert!(Instant::now() < deadline, "result queue did not fill");
        std::thread::yield_now();
    }
    assert_eq!(notifications.load(Ordering::Acquire), EVENT_CAPACITY);
    let watch = worker
        .shutdown_watch()
        .expect("history worker has a join owner");
    assert!(wait_for_joins(&[watch], deadline));
    let persistence = HistoryPersistence::open_existing(&database.path).unwrap();
    let (timestamp, _) = persistence
        .hydrate_with_timestamp(&"https://fixture.test".into(), &request())
        .unwrap()
        .expect("accepted history saves survive receiver shutdown");
    assert_eq!(timestamp, 1_780_000_000_000 + EVENT_CAPACITY as i64);
}
