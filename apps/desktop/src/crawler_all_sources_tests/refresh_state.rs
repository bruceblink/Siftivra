use std::sync::atomic::AtomicBool;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use super::*;
use crate::crawler_batch::CrawlerRefreshScope;

#[derive(Debug, Clone)]
struct Recorded {
    url: String,
    validators: ResponseValidators,
}

#[derive(Debug, Default)]
struct ConditionalGet {
    calls: Mutex<Vec<Recorded>>,
    responses: Mutex<BTreeMap<String, CrawlerHttpResponse>>,
}

impl CrawlerGet for ConditionalGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.calls.lock().unwrap().push(Recorded {
            url: endpoint.url.clone(),
            validators: validators.clone(),
        });
        if let Some(response) = self.responses.lock().unwrap().get(&endpoint.url) {
            return Ok(response.clone());
        }
        let mut response = SyntheticSourcesGet.get(request_id, endpoint, validators)?;
        response.headers.etag = Some(format!("\"{}\"", endpoint.url));
        response.headers.last_modified = Some("Sun, 20 Dec 2026 02:20:00 GMT".into());
        Ok(response)
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn install(state: &mut State, getter: Arc<dyn CrawlerGet>, now: Arc<AtomicU64>) {
    let clock = Arc::clone(&now);
    state.install_crawler_fixture_scoped(
        synthetic_endpoint_requests(getter).unwrap(),
        OBSERVED_AT_MILLIS,
        false,
        false,
        Some(Arc::new(CrawlerRefreshScope::new(move || {
            clock.load(Ordering::Acquire)
        }))),
    );
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
}

fn refresh(state: &mut State, all: bool) {
    assert!(state.refresh_crawler_fixture(all));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
}

fn advance(now: &AtomicU64) {
    now.fetch_add(120_000, Ordering::AcqRel);
}

fn override_status(getter: &ConditionalGet, status: u16) {
    let mut responses = getter.responses.lock().unwrap();
    responses.clear();
    for endpoint in SYNTHETIC_ENDPOINTS {
        responses.insert(
            endpoint.url.to_owned(),
            CrawlerHttpResponse::status(status, endpoint.url, b""),
        );
    }
}

#[test]
fn immediate_multi_source_refresh_does_not_repeat_gets() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, getter.clone(), now.clone());
    let previous = state.feed_items.clone();
    assert_eq!(getter.calls.lock().unwrap().len(), 6);
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls.lock().unwrap().len(), 6);
    assert!(matches!(state.status, FeedStatus::CrawlerNotDue { .. }));
    assert_eq!(
        state.status.label(),
        "Retry after 120 s. Keeping the current articles."
    );
    now.fetch_add(119_999, Ordering::AcqRel);
    refresh(&mut state, true);
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls.lock().unwrap().len(), 6);
    assert_eq!(
        state.status.label(),
        "Retry after 1 s. Keeping the current articles."
    );
    now.fetch_add(1, Ordering::AcqRel);
    refresh(&mut state, true);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(getter.calls.lock().unwrap().len(), 12);
    stop_and_reap(&mut state);
}

#[test]
fn conditional_responses_keep_each_endpoint_snapshot_including_empty() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let empty_endpoint = SYNTHETIC_ENDPOINTS[2];
    let mut empty =
        CrawlerHttpResponse::ok(empty_endpoint.url, b"<rss version=\"2.0\"><channel/></rss>");
    empty.headers.etag = Some(format!("\"{}\"", empty_endpoint.url));
    empty.headers.last_modified = Some("Sun, 20 Dec 2026 02:20:00 GMT".into());
    getter
        .responses
        .lock()
        .unwrap()
        .insert(empty_endpoint.url.into(), empty);
    let mut state = State::default();
    install(&mut state, getter.clone(), now.clone());
    assert_eq!(state.status, FeedStatus::Refreshed);
    let previous = state.feed_items.clone();
    assert_eq!(previous.len(), 5);
    override_status(&getter, 304);
    advance(&now);
    refresh(&mut state, true);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items, previous);
    let calls = getter.calls.lock().unwrap();
    assert_eq!(calls.len(), 12);
    for (first, second) in calls[..6].iter().zip(&calls[6..]) {
        assert_eq!(first.url, second.url);
        assert_eq!(first.validators, ResponseValidators::default());
        assert_eq!(second.validators.etag, Some(format!("\"{}\"", first.url)));
        assert_eq!(
            second.validators.last_modified.as_deref(),
            Some("Sun, 20 Dec 2026 02:20:00 GMT")
        );
    }
    drop(calls);
    stop_and_reap(&mut state);
}

#[test]
fn mixed_due_sources_do_not_start_any_part_of_an_all_batch() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, getter.clone(), now.clone());
    advance(&now);
    state.select_source("hackernews");
    refresh(&mut state, false);
    assert_eq!(getter.calls.lock().unwrap().len(), 8);
    state.select_source(ALL_SOURCES);
    let previous = state.feed_items.clone();
    refresh(&mut state, true);
    assert_eq!(
        state.status,
        FeedStatus::CrawlerNotDue {
            retry_after_millis: 120_000
        }
    );
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls.lock().unwrap().len(), 8);
    // The other source was not requested by the rejected batch.
    state.select_source("rust-blog");
    assert_eq!(state.status, FeedStatus::Refreshed);
    refresh(&mut state, false);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    advance(&now);
    state.select_source("hackernews");
    refresh(&mut state, false);
    assert_eq!(getter.calls.lock().unwrap().len(), 11);
    stop_and_reap(&mut state);
}

#[test]
fn changing_source_while_loading_clears_the_previous_retry_notice() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, getter.clone(), now);
    refresh(&mut state, true);
    assert!(matches!(state.status, FeedStatus::CrawlerNotDue { .. }));
    assert!(state.refresh_crawler_fixture(true));
    assert_eq!(state.status, FeedStatus::CrawlerLoading);
    state.select_source("rust-blog");
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(getter.calls.lock().unwrap().len(), 6);
    stop_and_reap(&mut state);
}

#[test]
fn blocked_batch_reports_the_latest_known_endpoint_deadline() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, getter.clone(), now.clone());
    advance(&now);
    state.select_source("hackernews");
    refresh(&mut state, false);
    now.fetch_add(30_000, Ordering::AcqRel);
    state.select_source("rust-blog");
    refresh(&mut state, false);
    let previous = state.feed_items.clone();
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    state.select_source(ALL_SOURCES);
    refresh(&mut state, true);
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    assert_eq!(
        state.status,
        FeedStatus::CrawlerNotDue {
            retry_after_millis: 120_000
        }
    );
    stop_and_reap(&mut state);
}

#[test]
fn failed_batch_keeps_accepted_validators_and_only_reserves_started_endpoints() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, getter.clone(), now.clone());
    let previous = state.feed_items.clone();
    let failed = SYNTHETIC_ENDPOINTS[1];
    getter.responses.lock().unwrap().insert(
        failed.url.into(),
        CrawlerHttpResponse::status(503, failed.url, b"unavailable"),
    );
    advance(&now);
    refresh(&mut state, true);
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls.lock().unwrap().len(), 8);
    getter.responses.lock().unwrap().clear();
    state.select_source("rust-blog");
    refresh(&mut state, false);
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    state.select_source(ALL_SOURCES);
    refresh(&mut state, true);
    assert!(matches!(state.status, FeedStatus::CrawlerNotDue { .. }));
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    advance(&now);
    override_status(&getter, 304);
    refresh(&mut state, true);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items, previous);
    for call in &getter.calls.lock().unwrap()[9..] {
        assert_eq!(call.validators.etag, Some(format!("\"{}\"", call.url)));
    }
    stop_and_reap(&mut state);
}

#[test]
fn queued_result_cancel_does_not_accept_new_endpoint_validators() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, getter.clone(), now.clone());
    let previous = state.feed_items.clone();
    for endpoint in SYNTHETIC_ENDPOINTS {
        let mut response = CrawlerHttpResponse::ok(endpoint.url, endpoint.body);
        response.headers.etag = Some("\"unaccepted\"".into());
        getter
            .responses
            .lock()
            .unwrap()
            .insert(endpoint.url.into(), response);
    }
    advance(&now);
    assert!(state.refresh_crawler_fixture(true));
    let deadline = Instant::now() + WAIT;
    while !state.crawler_waker_ready() {
        assert!(Instant::now() < deadline, "worker did not queue result");
        std::thread::yield_now();
    }
    state.cancel_crawler_refresh();
    assert!(!state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    refresh(&mut state, true);
    assert!(matches!(state.status, FeedStatus::CrawlerNotDue { .. }));
    assert_eq!(getter.calls.lock().unwrap().len(), 12);
    advance(&now);
    override_status(&getter, 304);
    refresh(&mut state, true);
    assert_eq!(state.feed_items, previous);
    for call in &getter.calls.lock().unwrap()[12..] {
        assert_eq!(call.validators.etag, Some(format!("\"{}\"", call.url)));
    }
    stop_and_reap(&mut state);
}

#[derive(Debug)]
struct BlockSecondEndpoint {
    inner: Arc<ConditionalGet>,
    armed: AtomicBool,
    entered: Sender<()>,
    release: Mutex<Receiver<()>>,
}

impl CrawlerGet for BlockSecondEndpoint {
    fn get(
        &self,
        id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let response = self.inner.get(id, endpoint, validators);
        if endpoint.url == SYNTHETIC_ENDPOINTS[1].url && self.armed.swap(false, Ordering::AcqRel) {
            self.entered.send(()).unwrap();
            self.release.lock().unwrap().recv().unwrap();
        }
        response
    }

    fn cancel(&self, _id: CrawlerRequestId) {}
    fn fence(&self, _id: CrawlerRequestId) {}
}

#[test]
fn cancelled_batch_reserves_only_started_endpoints() {
    let getter = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let blocking = Arc::new(BlockSecondEndpoint {
        inner: Arc::clone(&getter),
        armed: AtomicBool::new(false),
        entered: entered_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = State::default();
    install(&mut state, blocking.clone(), now.clone());
    let previous = state.feed_items.clone();
    blocking.armed.store(true, Ordering::Release);
    advance(&now);
    assert!(state.refresh_crawler_fixture(true));
    entered_rx.recv_timeout(WAIT).unwrap();
    state.cancel_crawler_refresh();
    release_tx.send(()).unwrap();
    assert!(!state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls.lock().unwrap().len(), 8);
    state.select_source("rust-blog");
    refresh(&mut state, false);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    state.select_source("hackernews");
    refresh(&mut state, false);
    assert!(matches!(state.status, FeedStatus::CrawlerNotDue { .. }));
    assert_eq!(getter.calls.lock().unwrap().len(), 9);
    advance(&now);
    override_status(&getter, 304);
    refresh(&mut state, false);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(getter.calls.lock().unwrap().len(), 11);
    stop_and_reap(&mut state);
}

#[test]
fn replacement_installation_does_not_reuse_endpoint_state() {
    let first = Arc::new(ConditionalGet::default());
    let second = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, first.clone(), now.clone());
    install(&mut state, second.clone(), now);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(first.calls.lock().unwrap().len(), 6);
    let calls = second.calls.lock().unwrap();
    assert_eq!(calls.len(), 6);
    assert!(
        calls
            .iter()
            .all(|call| call.validators == ResponseValidators::default())
    );
    drop(calls);
    stop_and_reap(&mut state);
}

#[test]
fn replacement_endpoint_url_and_policy_do_not_reuse_validators() {
    let first = Arc::new(ConditionalGet::default());
    let second = Arc::new(ConditionalGet::default());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let mut state = State::default();
    install(&mut state, first, now.clone());
    let url = "https://fixture.example/rust/replaced.xml";
    second
        .responses
        .lock()
        .unwrap()
        .insert(url.into(), CrawlerHttpResponse::ok(url, RUST_BLOG_MAIN));
    let mut source = SourcePolicy::new("rust-blog", "Replacement");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "rust-blog",
            "main",
            url,
            CrawlerSourceKind::Rss,
        ))
        .unwrap();
    let mut registry = SourceRegistry::default();
    registry.register(source).unwrap();
    for status in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
        registry.transition_status("rust-blog", status).unwrap();
    }
    registry
        .opt_in("rust-blog", "main", SYNTHETIC_NOW_MILLIS)
        .unwrap();
    let runtime = CrawlerRuntime::from_registry_with_getter(
        registry,
        "rust-blog",
        "main",
        SYNTHETIC_NOW_MILLIS,
        second.clone(),
    )
    .unwrap();
    state.install_crawler_fixture_scoped(
        vec![crate::crawler_batch::CrawlerEndpointRequest {
            runtime,
            source_id: "rust-blog".into(),
            endpoint_id: "main".into(),
            now_millis: SYNTHETIC_NOW_MILLIS,
        }],
        OBSERVED_AT_MILLIS,
        false,
        false,
        Some(Arc::new(CrawlerRefreshScope::new(move || {
            now.load(Ordering::Acquire)
        }))),
    );
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    let calls = second.calls.lock().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].url, url);
    assert_eq!(calls[0].validators, ResponseValidators::default());
    drop(calls);
    stop_and_reap(&mut state);
}

#[test]
fn discover_preview_reentry_starts_a_fresh_installation() {
    let mut state = State::default();
    state.discover_fixture();
    state.load_discover_mock();
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    refresh(&mut state, true);
    assert!(matches!(state.status, FeedStatus::CrawlerNotDue { .. }));
    state.set_workspace(Workspace::Feed);
    state.discover_fixture();
    state.load_discover_mock();
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    stop_and_reap(&mut state);
}
