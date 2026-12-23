use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use crate::feed::{
    FIXTURE_REMOTE_BATCH_JSON, FIXTURE_SOURCES_JSON, FeedStatus, REMOTE_FEED_REQUEST_ID,
    REMOTE_SOURCES_REQUEST_ID, fixture_sources,
};
use crate::state::{State, Workspace};

fn read_http_request(stream: &mut TcpStream) -> Vec<u8> {
    let mut request = Vec::new();
    let mut chunk = [0_u8; 4 * 1024];
    loop {
        let count = stream.read(&mut chunk).expect("read HTTP request");
        if count == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..count]);
        let Some(headers_end) = request.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let headers = String::from_utf8_lossy(&request[..headers_end]);
        let content_length = headers.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        });
        let Some(content_length) = content_length else {
            break;
        };
        if request.len() >= headers_end + 4 + content_length {
            break;
        }
    }
    request
}

fn start_delayed_http_fixture(
    body: Vec<u8>,
) -> (
    String,
    mpsc::Receiver<()>,
    mpsc::Sender<()>,
    JoinHandle<Vec<u8>>,
) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind delayed fixture");
    let address = listener.local_addr().expect("delayed fixture address");
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept delayed request");
        let request = read_http_request(&mut stream);
        started_tx.send(()).expect("delayed fixture start receiver");
        release_rx.recv().expect("release delayed response");
        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(response_headers.as_bytes());
        let _ = stream.write_all(&body);
        request
    });
    (format!("http://{address}"), started_rx, release_tx, worker)
}

fn sample_item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Sample title",
        "https://example.test/sample",
        "2026-12-20T00:00:00Z",
        "sample-source",
    )
}

fn poll_until_changed(state: &mut State, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if state.poll_remote() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn default_state_stays_offline_until_explicit_remote_action() {
    let mut state = State::default();
    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
    assert!(state.remote_control.is_none());

    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    state.remote_base_url = TextEdit::new(base_url);

    // Merely configuring the endpoint must not contact it. The request starts
    // only after the explicit refresh action below.
    assert!(started_rx.recv_timeout(Duration::from_millis(20)).is_err());
    state.begin_remote_refresh();
    started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("explicit refresh should start the local fixture request");
    assert!(state.remote_result.is_some());
    assert!(state.active_remote_transport().is_some());

    state.cancel_remote_refresh();
    release_tx.send(()).expect("release cancelled fixture response");
    worker.join().expect("local fixture worker");
    assert!(state.remote_result.is_none());
}

#[test]
fn invalid_remote_endpoint_fails_before_starting_transport() {
    let previous = vec![sample_item("previous")];
    let mut state = State {
        feed_items: previous.clone(),
        remote_base_url: TextEdit::new("file:///tmp/news"),
        ..State::default()
    };

    state.begin_remote_refresh();

    assert_eq!(
        state.status,
        FeedStatus::RemoteError("remote base URL must be an absolute HTTP(S) URL".to_owned())
    );
    assert!(state.remote_result.is_none());
    assert!(state.remote_control.is_none());
    assert_eq!(state.feed_items, previous);
}

#[test]
fn superseding_remote_refresh_cancels_transport_and_old_feed_cannot_win() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    let new_item = sample_item("new-remote");
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        ..State::default()
    };

    state.begin_remote_refresh();
    started_rx.recv().expect("old remote request started");
    let old_transport = state
        .active_remote_transport()
        .expect("native remote request control");

    let new_item_for_loader = new_item.clone();
    state.begin_remote_refresh_with(move |_| Ok(vec![new_item_for_loader]));
    assert!(
        old_transport.is_cancelled(REMOTE_FEED_REQUEST_ID),
        "superseding request must cancel the old transport"
    );

    let changed = poll_until_changed(&mut state, Duration::from_secs(1));
    let release_result = release_tx.send(());
    let worker_result = worker.join();
    poll_until_changed(&mut state, Duration::from_millis(100));
    assert!(changed, "new remote worker did not publish a result");
    release_result.expect("release old remote response");
    worker_result.expect("old remote fixture worker");
    assert_eq!(state.feed_items, vec![new_item]);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
}

#[test]
fn workspace_switch_cancels_source_discovery_transport() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_SOURCES_JSON.to_vec());
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        ..State::default()
    };

    state.begin_source_discovery();
    started_rx.recv().expect("source discovery request started");
    let old_transport = state
        .active_remote_transport()
        .expect("source discovery request control");

    state.set_workspace(Workspace::History);
    assert!(
        old_transport.is_cancelled(REMOTE_SOURCES_REQUEST_ID),
        "workspace switch must cancel source discovery transport"
    );
    assert!(state.remote_result.is_none());

    release_tx
        .send(())
        .expect("release source discovery response");
    worker.join().expect("source discovery fixture worker");
    poll_until_changed(&mut state, Duration::from_millis(100));
    assert_eq!(state.workspace, Workspace::History);
    assert_eq!(state.source_options, fixture_sources());
}

#[test]
fn explicit_remote_cancel_drops_pending_result_and_keeps_feed() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    let previous = vec![sample_item("previous")];
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        feed_items: previous.clone(),
        ..State::default()
    };

    state.begin_remote_refresh();
    started_rx.recv().expect("remote request started");
    let old_transport = state
        .active_remote_transport()
        .expect("remote request control");
    state.cancel_remote_refresh();

    assert!(old_transport.is_cancelled(REMOTE_FEED_REQUEST_ID));
    assert!(state.remote_result.is_none());
    assert_eq!(state.feed_items, previous);

    release_tx.send(()).expect("release cancelled response");
    worker.join().expect("cancelled remote fixture worker");
    poll_until_changed(&mut state, Duration::from_millis(100));
    assert_eq!(state.feed_items, previous);
}
