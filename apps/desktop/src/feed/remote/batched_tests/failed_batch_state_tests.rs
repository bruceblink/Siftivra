use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rune::{Env, Runtime, TextEdit};
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;

use super::{Reply, ids, read_request, write_response};
use crate::feed::{ALL_SOURCES, FeedStatus, SourceOption};
use crate::state::State;

fn settle(state: &mut State) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while state.has_remote_work() {
        state.poll_remote();
        assert!(Instant::now() < deadline, "refresh did not settle");
        thread::sleep(Duration::from_millis(1));
    }
}

fn connected(url: &str, sources: &[String]) -> State {
    let options: Vec<_> = sources
        .iter()
        .map(|id| SourceOption {
            id: id.clone(),
            name: id.clone(),
        })
        .collect();
    let node = RemoteNodeIdentity::new(url, "test-node").unwrap();
    State {
        remote_base_url: TextEdit::new(url),
        remote_feed_endpoint: Some(url.into()),
        remote_feed_node: Some(node.clone()),
        remote_source_directory_node: Some(node.clone()),
        remote_source_directory: Some((url.into(), options.clone())),
        source_options: options,
        reading_scope: crate::state::node_reading_scope(&node),
        selected_source: ALL_SOURCES.into(),
        status: FeedStatus::RemoteRefreshed,
        feed_items: vec![FeedItem::new(
            "old",
            "Previous",
            "https://example.test/old",
            "2026-12-20T00:00:00Z",
            "source-000",
        )],
        ..State::default()
    }
}

#[test]
fn changing_request_scope_clears_old_batch_diagnostics_without_clearing_feed() {
    use crate::remote_feed_result::BatchFailure;
    use crate::state::FeedTimeRange;

    let node = RemoteNodeIdentity::new("http://127.0.0.1:12345", "node-b").unwrap();
    let previous = FeedItem::new(
        "old",
        "Previous",
        "https://example.test/old",
        "2026-12-20T00:00:00Z",
        "source-a",
    );
    let initial = || State {
        remote_base_url: TextEdit::new(node.endpoint()),
        feed_items: vec![previous.clone()],
        status: FeedStatus::RemoteBatchError {
            node: node.clone(),
            failure: BatchFailure {
                message: "HTTP 503".into(),
                requested: [("source-a".into(), vec![])].into(),
                not_requested: 1,
                diagnostic_page: 0,
            },
        },
        ..State::default()
    };
    let mut source = initial();
    source.select_source("source-a");
    assert_eq!(source.status, FeedStatus::RemoteRefreshRequired);
    assert_eq!(
        source.feed_items.as_slice(),
        std::slice::from_ref(&previous)
    );

    let mut time = initial();
    time.select_feed_time_range(FeedTimeRange::Day);
    assert_eq!(time.status, FeedStatus::RemoteRefreshRequired);
    assert_eq!(time.feed_items.as_slice(), std::slice::from_ref(&previous));

    let mut runtime = Runtime::new(
        initial(),
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("settings-open");
    runtime.frame(0.0);
    runtime.click("remote-base-url");
    runtime.paste("4");
    runtime.frame(0.0);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshRequired);
    assert_eq!(runtime.state.feed_items, [previous]);
}

#[test]
fn cancelled_batch_cannot_publish_a_failure_after_source_change() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let (first, _) = crate::remote_transport_tests::accept_business(&listener);
        let first_sources = read_request(&first);
        write_response(first, &first_sources, Reply::Complete);
        let (second, _) = crate::remote_transport_tests::accept_business(&listener);
        let second_sources = read_request(&second);
        entered_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        write_response(second, &second_sources, Reply::Failure);
        [first_sources, second_sources]
    });
    let mut state = connected(&url, &ids(201));
    let previous = state.feed_items.clone();
    state.begin_remote_refresh();
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    state.select_source("source-001");
    release_tx.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while state.active_remote_worker_count() != 0 {
        state.poll_remote();
        assert!(Instant::now() < deadline, "cancelled worker did not finish");
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.selected_source, "source-001");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items, previous);
    assert_eq!(worker.join().unwrap().map(|batch| batch.len()), [100, 100]);
}

#[test]
fn failed_batch_preserves_feed_and_retry_requests_original_directory() {
    for failure in [Reply::Failure, Reply::Invalid] {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let worker = thread::spawn(move || {
            [
                Reply::Complete,
                failure,
                Reply::Complete,
                Reply::Complete,
                Reply::Complete,
            ]
            .into_iter()
            .map(|reply| {
                let (stream, _) = crate::remote_transport_tests::accept_business(&listener);
                let sources = read_request(&stream);
                write_response(stream, &sources, reply);
                sources
            })
            .collect::<Vec<_>>()
        });
        let mut sources = ids(201);
        sources[100] = "v2ex".into();
        let node = RemoteNodeIdentity::new(&url, "test-node").unwrap();
        let mut state = connected(&url, &sources);
        let previous = state.feed_items.clone();
        state.begin_remote_refresh();
        settle(&mut state);
        let FeedStatus::RemoteBatchError {
            node: failed_node,
            failure,
        } = &state.status
        else {
            panic!("expected batch error, got {:?}", state.status);
        };
        assert_eq!(failed_node, &node);
        assert_eq!(failure.requested["v2ex-share"], ["v2ex"]);
        assert_eq!(failure.not_requested, 1);
        assert!(!failure.message.contains("private-response-value"));
        assert_eq!(state.feed_items, previous);
        let mut runtime = Runtime::new(
            state,
            crate::ui::view,
            (1920.0, 1080.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        runtime.click("diagnostics-top-Last");
        runtime.frame(0.0);
        assert!(
            runtime
                .elements()
                .iter()
                .any(|element| element
                    .label
                    .as_deref()
                    .is_some_and(|label| label.contains("v2ex-share")
                        && label.contains("selected as v2ex")
                        && label.contains("not verified")))
        );
        let mut state = runtime.state;
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        assert_eq!(state.feed_items.len(), 201);
        let requests = worker.join().unwrap();
        assert_eq!(
            requests.iter().map(Vec::len).collect::<Vec<_>>(),
            [100, 100, 100, 100, 1]
        );
        assert_eq!(requests[0], requests[2]);
        assert_eq!(requests[1], requests[3]);
        assert_eq!(requests[3][0], "v2ex-share");
    }
}
