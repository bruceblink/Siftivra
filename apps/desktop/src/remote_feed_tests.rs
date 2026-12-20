use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use crate::feed::{FIXTURE_REMOTE_BATCH_JSON, FeedStatus};
use crate::state::State;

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

fn old_item() -> FeedItem {
    FeedItem::new(
        "old-item",
        "Old item retained after remote error",
        "https://example.test/articles/old-item",
        "2026-12-20T01:00:00Z",
        "hackernews",
    )
}

fn assert_remote_error(body: Vec<u8>, expected: &str) {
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
    assert!(changed, "remote worker did not publish an error result");
    worker.join().expect("batch fixture worker");

    match &state.status {
        FeedStatus::RemoteError(error) => assert!(
            error.contains(expected),
            "unexpected remote error: {error}"
        ),
        status => panic!("expected RemoteError, got {status:?}"),
    }
    assert_eq!(state.feed_items, vec![previous_item]);
}

#[test]
fn partial_source_error_is_visible_and_keeps_old_feed() {
    assert_remote_error(
        batch_body(true, Some("hackernews"), "source unavailable"),
        "partial: hackernews: source unavailable",
    );
}

#[test]
fn partial_generic_error_is_visible_and_keeps_old_feed() {
    assert_remote_error(
        batch_body(true, None, "remote service unavailable"),
        "partial: remote service unavailable",
    );
}
