use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use crate::feed::{FIXTURE_REMOTE_BATCH_JSON, FeedStatus};
use crate::state::State;

#[path = "remote_feed_tests/cache_status.rs"]
mod cache_status;
#[path = "remote_feed_tests/history_workspace.rs"]
mod history_workspace;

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

/// Read one complete bounded HTTP request before the fixture replies.
fn read_http_request(stream: &mut TcpStream) -> (Vec<u8>, Vec<u8>) {
    const MAX_REQUEST_BYTES: usize = 8 * 1024;
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .expect("set HTTP fixture read timeout");
    let mut reader = BufReader::new(&mut *stream).take(MAX_REQUEST_BYTES as u64);
    let mut headers = Vec::new();
    loop {
        let previous_len = headers.len();
        let count = reader
            .read_until(b'\n', &mut headers)
            .expect("read HTTP fixture header");
        assert!(
            count > 0,
            "fixture request ended before the header terminator"
        );
        assert!(
            headers[previous_len..].ends_with(b"\r\n"),
            "fixture request header line is truncated or over the 8 KiB limit"
        );
        if headers[previous_len..] == *b"\r\n" {
            break;
        }
    }
    let header_text = std::str::from_utf8(&headers).expect("fixture headers are valid UTF-8");
    let content_lengths = header_text
        .split("\r\n")
        .filter_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().expect("valid Content-Length"))
        })
        .collect::<Vec<_>>();
    assert_eq!(content_lengths.len(), 1, "one Content-Length is required");
    let body_length = content_lengths[0];
    assert!(
        body_length <= MAX_REQUEST_BYTES - headers.len(),
        "fixture request body exceeds the 8 KiB request limit"
    );
    let mut body = vec![0; body_length];
    reader
        .read_exact(&mut body)
        .expect("fixture request body is truncated");
    (headers, body)
}

fn start_batch_fixture(body: Vec<u8>) -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local batch fixture");
    let address = listener.local_addr().expect("batch fixture address");
    let worker = thread::spawn(move || {
        let catalog = crate::remote_transport_tests::batch_catalog(std::slice::from_ref(&body));
        let (mut stream, _) =
            crate::remote_transport_tests::accept_business_with_catalog(&listener, Some(&catalog));
        let (headers, request_body) = read_http_request(&mut stream);
        assert!(headers.starts_with(b"POST /api/v1/sources/batch HTTP/1.1\r\n"));
        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(response_headers.as_bytes())
            .expect("write batch response headers");
        stream.write_all(&body).expect("write batch response body");
        request_body
    });
    (format!("http://{address}"), worker)
}

fn start_sequential_batch_fixture(
    responses: Vec<(u16, Vec<u8>)>,
) -> (String, JoinHandle<Vec<Vec<u8>>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind sequential batch fixture");
    let address = listener
        .local_addr()
        .expect("sequential batch fixture address");
    let worker = thread::spawn(move || {
        let catalog = crate::remote_transport_tests::batch_catalog(
            &responses
                .iter()
                .map(|(_, body)| body.clone())
                .collect::<Vec<_>>(),
        );
        let mut request_bodies = Vec::with_capacity(responses.len());
        for (status, body) in responses {
            let (mut stream, _) = crate::remote_transport_tests::accept_business_with_catalog(
                &listener,
                Some(&catalog),
            );
            let (headers, request_body) = read_http_request(&mut stream);
            assert!(headers.starts_with(b"POST /api/v1/sources/batch HTTP/1.1\r\n"));
            request_bodies.push(request_body);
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
        request_bodies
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
fn explicit_remote_retry_after_repeated_http_errors_replaces_old_feed() {
    let _fixture_lock = fixture_lock();
    let (base_url, worker) = start_sequential_batch_fixture(vec![
        (503, b"temporary service failure".to_vec()),
        (503, b"service is still unavailable".to_vec()),
        (200, FIXTURE_REMOTE_BATCH_JSON.to_vec()),
    ]);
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
    assert!(changed, "second remote refresh did not publish HTTP error");
    assert!(state.remote_result.is_none());
    let FeedStatus::RemoteError(error) = &state.status else {
        panic!(
            "expected RemoteError after repeated HTTP 503, got {:?}",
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
    assert!(changed, "explicit retry did not publish success");
    let request_bodies = worker.join().expect("sequential batch fixture worker");
    assert_eq!(
        request_bodies.len(),
        3,
        "the fixture must receive two failed requests and one explicit retry"
    );
    assert_eq!(request_bodies[0], request_bodies[1]);
    assert_eq!(request_bodies[1], request_bodies[2]);
    let wire_request: serde_json::Value =
        serde_json::from_slice(&request_bodies[2]).expect("remote batch request JSON");
    assert_eq!(wire_request["sources"], serde_json::json!(["hackernews"]));
    assert!(wire_request.get("column").is_none());
    assert!(wire_request.get("type").is_none());
    assert_eq!(wire_request["limit"], 20);
    assert!(wire_request.get("latest").is_none());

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
