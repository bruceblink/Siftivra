use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use crate::feed::{FIXTURE_REMOTE_BATCH_JSON, FeedStatus};
use crate::state::State;

static REMOTE_FEED_FIXTURE_LOCK: Mutex<()> = Mutex::new(());

fn recover_lock<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    match lock.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn fixture_lock() -> MutexGuard<'static, ()> {
    recover_lock(&REMOTE_FEED_FIXTURE_LOCK)
}

#[test]
fn poisoned_fixture_lock_can_be_recovered_without_hiding_the_original_panic() {
    let lock = Arc::new(Mutex::new(()));
    let worker_lock = Arc::clone(&lock);
    let worker = thread::spawn(move || {
        let _guard = worker_lock.lock().expect("local fixture lock");
        panic!("synthetic fixture failure");
    });

    assert!(worker.join().is_err(), "the synthetic worker must fail");
    drop(recover_lock(&lock));
    assert!(
        lock.lock().is_err(),
        "the original poison marker must remain visible"
    );
}

fn batch_body(partial: bool, source_id: Option<&str>, message: &str) -> Vec<u8> {
    let mut body: serde_json::Value =
        serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).expect("remote batch fixture JSON");
    body["meta"]["partial"] = serde_json::Value::Bool(partial);
    body["errors"] = serde_json::json!([{
        "code": "SOURCE_ERROR",
        "sourceId": source_id,
        "message": message,
    }]);
    serde_json::to_vec(&body).expect("remote batch fixture serialization")
}

fn omitted_body() -> Vec<u8> {
    let mut body: serde_json::Value =
        serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).expect("remote batch fixture JSON");
    body["data"] = serde_json::json!([]);
    body["meta"]["resolvedSourceCount"] = serde_json::json!(0);
    body["meta"]["partial"] = serde_json::Value::Bool(true);
    body["meta"]["omittedSourceIds"] = serde_json::json!(["hackernews"]);
    body["meta"]["itemCount"] = serde_json::json!(0);
    body["meta"]["unfilteredItemCount"] = serde_json::json!(0);
    body["errors"] = serde_json::json!([]);
    serde_json::to_vec(&body).expect("remote batch fixture serialization")
}

fn start_batch_fixture(body: Vec<u8>) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local batch fixture");
    let address = listener.local_addr().expect("batch fixture address");
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept batch request");
        let mut request = [0_u8; 8 * 1024];
        let mut received = 0;
        while received < request.len() {
            let count = stream
                .read(&mut request[received..])
                .expect("read batch request");
            if count == 0 {
                break;
            }
            received += count;
            if request[..received]
                .windows(4)
                .any(|window| window == b"\r\n\r\n")
            {
                break;
            }
        }
        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(response_headers.as_bytes())
            .expect("write batch response headers");
        stream.write_all(&body).expect("write batch response body");
    });
    (format!("http://{address}"), worker)
}

fn start_sequential_batch_fixture(
    first_status: u16,
    first_body: Vec<u8>,
    second_body: Vec<u8>,
) -> (String, JoinHandle<()>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind sequential batch fixture");
    let address = listener
        .local_addr()
        .expect("sequential batch fixture address");
    let worker = thread::spawn(move || {
        for (status, body) in [(first_status, first_body), (200, second_body)] {
            let (mut stream, _) = listener.accept().expect("accept sequential batch request");
            let mut request = [0_u8; 8 * 1024];
            let mut received = 0;
            while received < request.len() {
                let count = stream
                    .read(&mut request[received..])
                    .expect("read sequential batch request");
                if count == 0 {
                    break;
                }
                received += count;
                if request[..received]
                    .windows(4)
                    .any(|window| window == b"\r\n\r\n")
                {
                    break;
                }
            }
            let reason = if status == 200 {
                "OK"
            } else {
                "Service Unavailable"
            };
            let response_headers = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            stream
                .write_all(response_headers.as_bytes())
                .expect("write sequential batch response headers");
            stream
                .write_all(&body)
                .expect("write sequential batch response body");
        }
    });
    (format!("http://{address}"), worker)
}

fn old_item() -> FeedItem {
    FeedItem::new(
        "old-item",
        "Old item retained after remote error",
        "https://example.test/articles/old-item",
        "2026-12-20T01:00:00Z",
        "hackernews",
    )
}

fn assert_remote_degraded(body: Vec<u8>, expected: &str) {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) = start_batch_fixture(body);
    let previous_item = old_item();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_remote_refresh();
    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(changed, "remote worker did not publish a degraded result");
    worker.join().expect("batch fixture worker");

    match &state.status {
        FeedStatus::RemoteDegraded(degraded) => {
            assert!(degraded.label().contains("Remote degraded"));
            assert!(degraded.label().contains("previous Feed retained"));
            assert!(degraded.label().contains(expected));
        }
        status => panic!("expected RemoteDegraded, got {status:?}"),
    }
    assert_eq!(state.feed_items, vec![previous_item]);
}

#[test]
fn partial_source_error_is_visible_and_keeps_old_feed() {
    assert_remote_degraded(
        batch_body(true, Some("hackernews"), "source unavailable"),
        "hackernews [SOURCE_ERROR]: source unavailable",
    );
}

#[test]
fn unrelated_source_error_is_remote_error_and_keeps_old_feed() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) = start_batch_fixture(batch_body(
        true,
        Some("unrelated-source"),
        "unrelated source failed",
    ));
    let previous_item = old_item();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_remote_refresh();
    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(changed, "remote worker did not publish the contract error");
    worker.join().expect("batch fixture worker");

    let FeedStatus::RemoteError(error) = &state.status else {
        panic!("expected RemoteError, got {:?}", state.status);
    };
    assert!(
        error.contains("violates the wire contract"),
        "unexpected contract error: {error}"
    );
    assert_eq!(state.feed_items, vec![previous_item]);
}

#[test]
fn partial_generic_error_is_visible_and_keeps_old_feed() {
    assert_remote_degraded(
        batch_body(true, None, "remote service unavailable"),
        "remote service [SOURCE_ERROR]: remote service unavailable",
    );
}

#[test]
fn public_remote_loader_keeps_partial_error_boundary() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) =
        start_batch_fixture(batch_body(true, Some("hackernews"), "source unavailable"));

    let error = crate::load_remote_items(&base_url).expect_err("partial response must not load");
    worker.join().expect("batch fixture worker");

    assert_eq!(
        error,
        "remote response partial: hackernews: source unavailable"
    );
}

#[test]
fn partial_items_are_retained_as_diagnostics_and_do_not_replace_old_feed() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) =
        start_batch_fixture(batch_body(true, Some("hackernews"), "source unavailable"));
    let previous_item = old_item();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_remote_refresh();
    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    worker.join().expect("batch fixture worker");

    let FeedStatus::RemoteDegraded(degraded) = &state.status else {
        panic!("expected degraded remote status, got {:?}", state.status);
    };
    assert_eq!(degraded.items.len(), 2);
    assert_eq!(degraded.errors.len(), 1);
    assert_eq!(degraded.errors[0].source_id.as_deref(), Some("hackernews"));
    assert_eq!(state.feed_items, vec![previous_item]);
    assert!(
        !state
            .feed_items
            .iter()
            .any(|item| item.id == "fixture-rust-offline")
    );
}

#[test]
fn partial_omitted_source_is_degraded_and_keeps_old_feed() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) = start_batch_fixture(omitted_body());
    let previous_item = old_item();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_remote_refresh();
    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    worker.join().expect("batch fixture worker");

    let FeedStatus::RemoteDegraded(degraded) = &state.status else {
        panic!("expected degraded remote status, got {:?}", state.status);
    };
    assert!(degraded.items.is_empty());
    assert!(degraded.errors.is_empty());
    assert_eq!(degraded.omitted_source_ids, ["hackernews"]);
    assert_eq!(state.feed_items, vec![previous_item]);
    assert!(state.status.label().contains("1 source(s) omitted"));
}

#[test]
fn non_partial_error_remains_remote_error_and_keeps_old_feed() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) =
        start_batch_fixture(batch_body(false, Some("hackernews"), "source unavailable"));
    let previous_item = old_item();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_remote_refresh();
    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    worker.join().expect("batch fixture worker");

    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
    assert_eq!(state.feed_items, vec![previous_item]);
}

#[test]
fn explicit_remote_retry_after_http_error_replaces_old_feed() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) = start_sequential_batch_fixture(
        503,
        b"temporary service failure".to_vec(),
        FIXTURE_REMOTE_BATCH_JSON.to_vec(),
    );
    let previous_item = old_item();
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_remote_refresh();
    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(changed, "first remote refresh did not publish HTTP error");
    assert!(state.remote_result.is_none());
    let FeedStatus::RemoteError(error) = &state.status else {
        panic!(
            "expected RemoteError after HTTP 503, got {:?}",
            state.status
        );
    };
    assert!(error.contains("HTTP 503"), "unexpected HTTP error: {error}");
    assert_eq!(state.feed_items, vec![previous_item.clone()]);

    state.begin_remote_refresh();
    assert!(state.remote_result.is_some());
    changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(Duration::from_millis(10));
    }
    assert!(changed, "retry remote refresh did not publish success");
    worker.join().expect("sequential batch fixture worker");

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(state.remote_result.is_none());
    assert_ne!(state.feed_items, vec![previous_item]);
    assert_eq!(state.feed_items.len(), 2);
    assert!(
        state
            .feed_items
            .iter()
            .any(|item| item.id == "fixture-rust-offline")
    );
    assert!(
        state
            .source_options
            .iter()
            .any(|source| source.id == "hackernews")
    );
}
