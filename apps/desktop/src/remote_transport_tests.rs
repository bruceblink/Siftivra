use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rune::TextEdit;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{
    FIXTURE_REMOTE_BATCH_JSON, FIXTURE_SOURCES_JSON, FeedStatus, REMOTE_FEED_REQUEST_ID,
    REMOTE_SOURCES_REQUEST_ID, fixture_sources,
};
use crate::state::{State, Workspace};

#[path = "remote_transport_tests/connected_refresh.rs"]
mod connected_refresh;
#[path = "remote_transport_tests/empty_directory.rs"]
mod empty_directory;
#[path = "remote_transport_tests/node_fixture.rs"]
mod node_fixture;
#[path = "remote_transport_tests/node_scopes.rs"]
mod node_scopes;
pub(crate) use node_fixture::{batch_catalog, is_batch_response};
#[path = "remote_transport_tests/source_directory.rs"]
mod source_directory;
#[path = "remote_transport_tests/source_selection.rs"]
mod source_selection;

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

/// Serves node discovery for existing business-request fixtures. Dedicated
/// node tests record every request separately.
pub(crate) fn accept_business(listener: &TcpListener) -> (TcpStream, std::net::SocketAddr) {
    accept_business_with_catalog(listener, None)
}

/// Optionally answers the catalog request for batch-only business fixtures.
pub(crate) fn accept_business_with_catalog(
    listener: &TcpListener,
    catalog: Option<&[u8]>,
) -> (TcpStream, std::net::SocketAddr) {
    loop {
        let deadline = Instant::now() + Duration::from_secs(5);
        let (mut stream, address) = loop {
            match listener.accept() {
                Ok(connection) => break connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    assert!(Instant::now() < deadline, "missing local request");
                    thread::sleep(Duration::from_millis(1));
                }
                Err(error) => panic!("accept local request: {error}"),
            }
        };
        stream.set_nonblocking(false).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .expect("set local request timeout");
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut peek = [0_u8; 8192];
        let first_line = loop {
            let count = stream.peek(&mut peek).expect("inspect local request");
            assert!(count > 0, "local request closed before headers");
            if let Some(end) = peek[..count].iter().position(|byte| *byte == b'\n') {
                break String::from_utf8_lossy(&peek[..end]).into_owned();
            }
            assert!(Instant::now() < deadline, "local request line timed out");
            thread::sleep(Duration::from_millis(1));
        };
        let node_request = first_line.starts_with("GET /api/v1/node ");
        let catalog_request = first_line.starts_with("GET /api/v1/sources ") && catalog.is_some();
        if !node_request && !catalog_request {
            stream
                .set_read_timeout(None)
                .expect("reset request timeout");
            return (stream, address);
        }
        read_http_request(&mut stream);
        let body = if catalog_request {
            catalog.expect("catalog was supplied")
        } else {
            node_fixture::NODE_BODY
        };
        write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
        .expect("write node response headers");
        stream.write_all(body).expect("write node response");
    }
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
        let catalog = is_batch_response(&body).then(|| batch_catalog(std::slice::from_ref(&body)));
        let (mut stream, _) = accept_business_with_catalog(&listener, catalog.as_deref());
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

struct CountingHttpFixture {
    base_url: String,
    request_count: Arc<AtomicUsize>,
    request_rx: mpsc::Receiver<Vec<u8>>,
    release_tx: mpsc::Sender<()>,
    worker: JoinHandle<()>,
}

fn start_counting_http_fixture(body: Vec<u8>) -> CountingHttpFixture {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind counting fixture");
    let address = listener.local_addr().expect("counting fixture address");
    let request_count = Arc::new(AtomicUsize::new(0));
    let (request_tx, request_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let count_for_worker = Arc::clone(&request_count);
    let worker = thread::spawn(move || {
        let catalog = is_batch_response(&body).then(|| batch_catalog(std::slice::from_ref(&body)));
        let (mut stream, _) = accept_business_with_catalog(&listener, catalog.as_deref());
        count_for_worker.fetch_add(1, Ordering::SeqCst);
        let request = read_http_request(&mut stream);
        request_tx
            .send(request)
            .expect("counting fixture request receiver");
        release_rx.recv().expect("release counting response");
        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream
            .write_all(response_headers.as_bytes())
            .expect("write counting response headers");
        stream
            .write_all(&body)
            .expect("write counting response body");
    });
    CountingHttpFixture {
        base_url: format!("http://{address}"),
        request_count,
        request_rx,
        release_tx,
        worker,
    }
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
    release_tx
        .send(())
        .expect("release cancelled fixture response");
    worker.join().expect("local fixture worker");
    assert!(state.remote_result.is_none());
}

#[test]
fn discover_and_connect_only_increment_spy_after_explicit_actions() {
    let discover = start_counting_http_fixture(FIXTURE_SOURCES_JSON.to_vec());
    let mut state = State {
        remote_base_url: TextEdit::new(discover.base_url.clone()),
        appearance: crate::design_system::Appearance::Light,
        filter_text: TextEdit::new("offline"),
        ..State::default()
    };

    assert_eq!(discover.request_count.load(Ordering::SeqCst), 0);
    assert!(
        discover
            .request_rx
            .recv_timeout(Duration::from_millis(20))
            .is_err()
    );
    state.begin_source_discovery();
    let discover_request = discover
        .request_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("Discover must start the local request");
    assert_eq!(discover.request_count.load(Ordering::SeqCst), 1);
    assert!(String::from_utf8_lossy(&discover_request).starts_with("GET /api/v1/sources "));
    state.cancel_remote_refresh();
    discover
        .release_tx
        .send(())
        .expect("release Discover response");
    discover.worker.join().expect("Discover fixture worker");

    let connect = start_counting_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    state.remote_base_url = TextEdit::new(connect.base_url.clone());
    state.selected_source = crate::feed::ALL_SOURCES.to_owned();
    assert_eq!(connect.request_count.load(Ordering::SeqCst), 0);
    assert!(
        connect
            .request_rx
            .recv_timeout(Duration::from_millis(20))
            .is_err()
    );
    state.begin_remote_refresh();
    let connect_request = connect
        .request_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("Connect must start the local request");
    assert_eq!(connect.request_count.load(Ordering::SeqCst), 1);
    assert!(
        String::from_utf8_lossy(&connect_request).starts_with("POST /api/v1/sources/batch "),
        "unexpected Connect request: {}",
        String::from_utf8_lossy(&connect_request)
    );
    state.cancel_remote_refresh();
    connect
        .release_tx
        .send(())
        .expect("release Connect response");
    connect.worker.join().expect("Connect fixture worker");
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
    let feed_sources = state.source_options.clone();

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
    assert!(state.source_options.is_empty());

    release_tx
        .send(())
        .expect("release source discovery response");
    worker.join().expect("source discovery fixture worker");
    poll_until_changed(&mut state, Duration::from_millis(100));
    assert_eq!(state.workspace, Workspace::History);
    assert!(state.source_options.is_empty());

    state.set_workspace(Workspace::Feed);
    assert_eq!(state.source_options, feed_sources);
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

#[test]
fn feed_response_for_changed_endpoint_does_not_replace_existing_state() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    let previous: Vec<_> = (0..6)
        .map(|index| sample_item(&format!("previous-{index}")))
        .collect();
    let mut state = State {
        feed_items: previous.clone(),
        selected_item: Some(previous[3].id.clone()),
        selected_source: "hackernews".into(),
        remote_base_url: TextEdit::new(base_url),
        ..State::default()
    };
    state.set_reading_status(&previous[3].id, ReadingStatus::Saved);
    state.record_feed_scroll_for_items(&previous, 280.0, 104.0, "feed|all");
    let previous_scroll_offset = state.feed_scroll_offset;
    let previous_scroll_anchor_id = state.feed_scroll_anchor_id.clone();

    state.begin_remote_refresh();
    started_rx.recv().expect("remote request started");
    state.remote_base_url = TextEdit::new("http://other.example.test");
    release_tx.send(()).expect("release fixture response");
    worker.join().expect("remote fixture worker");

    assert!(poll_until_changed(&mut state, Duration::from_secs(1)));
    assert_eq!(state.feed_items, previous);
    assert_eq!(state.selected_item.as_deref(), Some("previous-3"));
    assert_eq!(state.selected_source, "hackernews");
    assert_eq!(state.reading_status("previous-3"), ReadingStatus::Saved);
    assert_eq!(state.feed_scroll_offset, previous_scroll_offset);
    assert_eq!(state.feed_scroll_anchor_id, previous_scroll_anchor_id);
    assert!(matches!(state.status, FeedStatus::RemoteError(message)
        if message.contains("scope changed") && message.contains("refresh again")));
}

#[test]
fn feed_response_for_changed_source_filter_does_not_replace_existing_state() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    let previous = sample_item("previous");
    let mut state = State {
        feed_items: vec![previous.clone()],
        selected_item: Some(previous.id.clone()),
        selected_source: crate::feed::ALL_SOURCES.into(),
        remote_base_url: TextEdit::new(base_url),
        ..State::default()
    };

    state.begin_remote_refresh();
    started_rx.recv().expect("remote request started");
    state.selected_source = "hackernews".into();
    release_tx.send(()).expect("release fixture response");
    worker.join().expect("remote fixture worker");

    assert!(poll_until_changed(&mut state, Duration::from_secs(1)));
    assert_eq!(state.feed_items, vec![previous.clone()]);
    assert_eq!(state.selected_item.as_deref(), Some(previous.id.as_str()));
    assert!(matches!(state.status, FeedStatus::RemoteError(message)
        if message.contains("scope changed") && message.contains("refresh again")));
}

#[test]
fn source_discovery_response_for_changed_endpoint_preserves_source_selection() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_SOURCES_JSON.to_vec());
    let previous_sources = fixture_sources();
    let mut state = State {
        source_options: previous_sources.clone(),
        selected_source: "hackernews".into(),
        remote_base_url: TextEdit::new(base_url),
        ..State::default()
    };

    state.begin_source_discovery();
    started_rx.recv().expect("source discovery request started");
    state.remote_base_url = TextEdit::new("http://other.example.test");
    release_tx.send(()).expect("release fixture response");
    worker.join().expect("source discovery fixture worker");

    assert!(poll_until_changed(&mut state, Duration::from_secs(1)));
    assert_eq!(state.source_options, previous_sources);
    assert_eq!(state.selected_source, "hackernews");
    assert!(
        matches!(state.status, FeedStatus::RemoteSourcesError(message)
        if message.contains("scope changed") && message.contains("discover again"))
    );
}

#[test]
fn source_filter_change_does_not_reject_source_discovery_response() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_SOURCES_JSON.to_vec());
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        ..State::default()
    };

    state.begin_source_discovery();
    started_rx.recv().expect("source discovery request started");
    state.selected_source = "hackernews".into();
    release_tx.send(()).expect("release fixture response");
    worker.join().expect("source discovery fixture worker");

    assert!(poll_until_changed(&mut state, Duration::from_secs(1)));
    assert_eq!(state.selected_source, "hackernews");
    assert_eq!(state.source_options, fixture_sources()[..1]);
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
}

#[test]
fn feed_response_accepts_a_canonical_equivalent_endpoint_edit() {
    let (base_url, started_rx, release_tx, worker) =
        start_delayed_http_fixture(FIXTURE_REMOTE_BATCH_JSON.to_vec());
    let mut state = State {
        remote_base_url: TextEdit::new(format!("{base_url}/")),
        selected_source: "hackernews".into(),
        ..State::default()
    };

    state.begin_remote_refresh();
    started_rx.recv().expect("remote request started");
    state.remote_base_url = TextEdit::new(format!("{base_url}///"));
    release_tx.send(()).expect("release fixture response");
    worker.join().expect("remote fixture worker");

    assert!(poll_until_changed(&mut state, Duration::from_secs(1)));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(!state.feed_items.is_empty());
}
