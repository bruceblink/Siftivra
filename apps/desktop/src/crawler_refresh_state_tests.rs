use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use siftivra_crawler::{
    CrawlerEndpoint, CrawlerHttpResponse, CrawlerSourceKind, ResponseValidators,
    SourceEndpointPolicy, SourcePolicy, SourceRegistry, SourceRightsStatus,
};
use siftivra_crawler_transport::{CrawlerGet, CrawlerRequestId, CrawlerRuntime, TransportError};

use super::{
    SYNTHETIC_ENDPOINT_URL, SYNTHETIC_NOW_MILLIS, SYNTHETIC_RSS,
    crawler_opt_in_fixture_scene_with_clock, crawler_opt_in_fixture_scene_with_getter,
};
use crate::state::State;

const WAIT: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct RecordingGet {
    calls: Arc<Mutex<Vec<ResponseValidators>>>,
}

impl CrawlerGet for RecordingGet {
    fn get(
        &self,
        _request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.calls.lock().unwrap().push(validators.clone());
        let mut response = CrawlerHttpResponse::ok(endpoint.url.clone(), SYNTHETIC_RSS);
        response.headers.etag = Some("\"v1\"".into());
        response.headers.last_modified = Some("Sun, 20 Dec 2026 02:20:00 GMT".into());
        assert_eq!(endpoint.url, SYNTHETIC_ENDPOINT_URL);
        Ok(response)
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

#[test]
fn immediate_rss_refresh_does_not_get_again_before_the_interval() {
    let calls = Arc::new(Mutex::new(Vec::new()));
    let getter = Arc::new(RecordingGet {
        calls: Arc::clone(&calls),
    });
    let mut state = State::default();
    crawler_opt_in_fixture_scene_with_getter(&mut state, getter);
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let previous = state.feed_items.clone();
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(
        state.status.label(),
        "Refresh is not due yet. Keeping the current articles."
    );
    assert!(!matches!(
        state.status,
        crate::feed::FeedStatus::RemoteDegraded(_)
    ));
    state.prepare_crawler_quit();
    let worker = state.crawler_worker.take().unwrap();
    assert!(
        crate::crawler_worker::tests::join_worker_for_test(worker, WAIT)
            .unwrap()
            .1
    );
}

#[derive(Debug)]
struct ScriptedGet {
    responses: Mutex<VecDeque<CrawlerHttpResponse>>,
    calls: Arc<Mutex<Vec<ResponseValidators>>>,
}

impl CrawlerGet for ScriptedGet {
    fn get(
        &self,
        _request_id: Option<CrawlerRequestId>,
        _endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.calls.lock().unwrap().push(validators.clone());
        Ok(self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .expect("scripted response"))
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn response(status: u16, body: &[u8], tag: &str) -> CrawlerHttpResponse {
    let mut response = CrawlerHttpResponse::status(status, SYNTHETIC_ENDPOINT_URL, body);
    response.headers.etag = Some(tag.into());
    response.headers.last_modified = Some("Sun, 20 Dec 2026 02:20:00 GMT".into());
    response
}

fn scripted(
    responses: Vec<CrawlerHttpResponse>,
) -> (State, Arc<AtomicU64>, Arc<Mutex<Vec<ResponseValidators>>>) {
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let clock = Arc::clone(&now);
    let calls = Arc::new(Mutex::new(Vec::new()));
    let getter = Arc::new(ScriptedGet {
        responses: Mutex::new(responses.into()),
        calls: Arc::clone(&calls),
    });
    let mut state = State::default();
    crawler_opt_in_fixture_scene_with_clock(&mut state, getter, move || {
        clock.load(Ordering::Acquire)
    });
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    (state, now, calls)
}

fn refresh(state: &mut State, now: &AtomicU64) {
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
}

fn stop(state: &mut State) {
    state.prepare_crawler_quit();
    let worker = state.crawler_worker.take().unwrap();
    assert!(
        crate::crawler_worker::tests::join_worker_for_test(worker, WAIT)
            .unwrap()
            .1
    );
}

#[test]
fn conditional_refresh_preserves_success_and_empty_across_failures() {
    let (mut state, now, calls) = scripted(vec![
        response(200, SYNTHETIC_RSS, "\"v1\""),
        response(304, b"", "\"v2\""),
        response(503, b"", "\"error\""),
        response(200, b"<rss version=\"2.0\"><channel/></rss>", "\"empty\""),
        response(304, b"", "\"empty\""),
    ]);
    let first = state.feed_items.clone();
    assert_eq!(first.len(), 1);
    refresh(&mut state, &now);
    assert_eq!(state.feed_items, first);
    refresh(&mut state, &now);
    assert_eq!(state.feed_items, first);
    assert!(matches!(
        state.status,
        crate::feed::FeedStatus::RemoteDegraded(_)
    ));
    refresh(&mut state, &now);
    assert!(state.feed_items.is_empty());
    refresh(&mut state, &now);
    assert!(state.feed_items.is_empty());
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[0], ResponseValidators::default());
    assert_eq!(calls[1].etag.as_deref(), Some("\"v1\""));
    assert_eq!(
        calls[1].last_modified.as_deref(),
        Some("Sun, 20 Dec 2026 02:20:00 GMT")
    );
    assert_eq!(calls[2].etag.as_deref(), Some("\"v2\""));
    assert_eq!(calls[3].etag.as_deref(), Some("\"v2\""));
    assert_eq!(calls[4].etag.as_deref(), Some("\"empty\""));
    drop(calls);
    stop(&mut state);
}

#[test]
fn queued_unaccepted_result_reserves_interval_without_accepting_validators() {
    let (mut state, now, calls) = scripted(vec![
        response(200, SYNTHETIC_RSS, "\"accepted\""),
        response(
            200,
            b"<rss version=\"2.0\"><channel/></rss>",
            "\"unaccepted\"",
        ),
        response(304, b"", "\"accepted\""),
    ]);
    let previous = state.feed_items.clone();
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(true));
    let deadline = Instant::now() + WAIT;
    while !state.crawler_waker_ready() {
        assert!(Instant::now() < deadline, "worker did not queue result");
        std::thread::yield_now();
    }
    state.cancel_crawler_refresh();
    assert!(!state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(
        calls.lock().unwrap().len(),
        2,
        "cancelled attempt reserves its interval"
    );
    refresh(&mut state, &now);
    assert_eq!(state.feed_items, previous);
    assert_eq!(
        calls.lock().unwrap()[2].etag.as_deref(),
        Some("\"accepted\"")
    );
    stop(&mut state);
}

#[derive(Debug)]
struct BlockingSecondGet {
    inner: ScriptedGet,
    entered: Sender<()>,
    release: Mutex<Receiver<()>>,
    count: AtomicU64,
}

impl CrawlerGet for BlockingSecondGet {
    fn get(
        &self,
        id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        if self.count.fetch_add(1, Ordering::AcqRel) == 1 {
            self.entered.send(()).unwrap();
            self.release.lock().unwrap().recv().unwrap();
        }
        self.inner.get(id, endpoint, validators)
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

#[test]
fn cancelled_in_flight_attempt_cannot_replace_the_accepted_snapshot() {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let getter = Arc::new(BlockingSecondGet {
        inner: ScriptedGet {
            responses: Mutex::new(
                vec![
                    response(200, SYNTHETIC_RSS, "\"accepted\""),
                    response(
                        200,
                        b"<rss version=\"2.0\"><channel/></rss>",
                        "\"cancelled\"",
                    ),
                    response(304, b"", "\"accepted\""),
                ]
                .into(),
            ),
            calls: Arc::clone(&calls),
        },
        entered: entered_tx,
        release: Mutex::new(release_rx),
        count: AtomicU64::new(0),
    });
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let clock = Arc::clone(&now);
    let mut state = State::default();
    crawler_opt_in_fixture_scene_with_clock(&mut state, getter, move || {
        clock.load(Ordering::Acquire)
    });
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let previous = state.feed_items.clone();
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(true));
    entered_rx.recv_timeout(WAIT).unwrap();
    state.cancel_crawler_refresh();
    release_tx.send(()).unwrap();
    assert!(!state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(calls.lock().unwrap().len(), 2);
    refresh(&mut state, &now);
    assert_eq!(state.feed_items, previous);
    assert_eq!(
        calls.lock().unwrap()[2].etag.as_deref(),
        Some("\"accepted\"")
    );
    stop(&mut state);
}

#[test]
fn replacing_the_scene_does_not_reuse_previous_validators_or_reservations() {
    let (mut state, _, calls) = scripted(vec![response(200, SYNTHETIC_RSS, "\"old\"")]);
    let new_calls = Arc::new(Mutex::new(Vec::new()));
    let url = "https://fixture.example/replacement.xml";
    let mut replacement = response(200, SYNTHETIC_RSS, "\"new\"");
    replacement.final_url = Some(url.into());
    let getter = Arc::new(ScriptedGet {
        responses: Mutex::new(vec![replacement].into()),
        calls: Arc::clone(&new_calls),
    });
    let mut source = SourcePolicy::new("synthetic-rss", "Replacement RSS");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "synthetic-rss",
            "release-fixture",
            url,
            CrawlerSourceKind::Rss,
        ))
        .unwrap();
    let mut registry = SourceRegistry::default();
    registry.register(source).unwrap();
    for status in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
        registry.transition_status("synthetic-rss", status).unwrap();
    }
    registry
        .opt_in("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS)
        .unwrap();
    let runtime = CrawlerRuntime::from_registry_with_getter(
        registry,
        "synthetic-rss",
        "release-fixture",
        SYNTHETIC_NOW_MILLIS,
        getter,
    )
    .unwrap();
    state.install_crawler_fixture_scoped(
        vec![crate::crawler_batch::CrawlerEndpointRequest {
            runtime,
            source_id: "synthetic-rss".into(),
            endpoint_id: "release-fixture".into(),
            now_millis: SYNTHETIC_NOW_MILLIS,
        }],
        SYNTHETIC_NOW_MILLIS,
        false,
        false,
        Some(Arc::new(crate::crawler_batch::CrawlerRefreshScope::new(
            || SYNTHETIC_NOW_MILLIS,
        ))),
    );
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, crate::feed::FeedStatus::Refreshed);
    assert_eq!(calls.lock().unwrap().len(), 1);
    assert_eq!(
        *new_calls.lock().unwrap(),
        vec![ResponseValidators::default()]
    );
    stop(&mut state);
}
