use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::*;
use crate::crawler_batch::CrawlerBatchError;
use crate::crawler_worker::tests::join_worker_for_test;

const WAIT: Duration = Duration::from_secs(2);

#[derive(Debug)]
struct TestGet {
    top: Mutex<Vec<u8>>,
    overrides: Mutex<BTreeMap<String, CrawlerHttpResponse>>,
    calls: Mutex<Vec<(String, Option<CrawlerRequestId>, ResponseValidators)>>,
}

impl TestGet {
    fn new(top: &[u8]) -> Arc<Self> {
        Arc::new(Self {
            top: Mutex::new(top.to_vec()),
            overrides: Mutex::default(),
            calls: Mutex::default(),
        })
    }

    fn set_top(&self, top: &[u8]) {
        *self.top.lock().unwrap_or_else(PoisonError::into_inner) = top.to_vec();
    }

    fn urls(&self) -> Vec<String> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .map(|(url, _, _)| url.clone())
            .collect()
    }

    fn respond(&self, url: &str, response: CrawlerHttpResponse) {
        self.overrides
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(url.to_owned(), response);
    }

    fn clear_responses(&self) {
        self.overrides
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clear();
    }

    fn calls(&self) -> Vec<(String, Option<CrawlerRequestId>, ResponseValidators)> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl CrawlerGet for TestGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.calls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((endpoint.url.clone(), request_id, validators.clone()));
        if let Some(response) = self
            .overrides
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&endpoint.url)
        {
            return Ok(response.clone());
        }
        let mut response = if endpoint.url == TOP_URL {
            CrawlerHttpResponse::ok(
                endpoint.url.clone(),
                self.top
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone(),
            )
        } else {
            SyntheticGet.get(request_id, endpoint, validators)?
        };
        response.headers.etag = Some(format!("\"{}\"", endpoint.url));
        response.headers.last_modified = Some(format!("modified {}", endpoint.url));
        Ok(response)
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn wait(state: &mut State) {
    assert!(
        state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("worker publishes")
    );
}

fn stop(state: &mut State) {
    state.prepare_crawler_quit();
    let worker = state.crawler_worker.take().expect("worker exists");
    assert!(join_worker_for_test(worker, WAIT).expect("worker joins").1);
}

fn ids(state: &State) -> Vec<String> {
    state
        .feed_items
        .iter()
        .map(|item| item.id.clone())
        .collect()
}

fn test_scene(state: &mut State, getter: Arc<dyn CrawlerGet>) -> Arc<AtomicU64> {
    let now = Arc::new(AtomicU64::new(NOW));
    let clock = Arc::clone(&now);
    scene_with_scope(
        state,
        getter,
        Arc::new(CrawlerRefreshScope::new(move || {
            clock.load(Ordering::Acquire)
        })),
    );
    now
}

fn advance(now: &AtomicU64) {
    now.fetch_add(120_000, Ordering::AcqRel);
}

#[test]
fn immediate_discovery_refresh_does_not_repeat_gets() {
    let getter = TestGet::new(b"[301,302]");
    let mut state = State::default();
    test_scene(&mut state, getter.clone());
    wait(&mut state);
    let previous = state.feed_items.clone();
    assert_eq!(getter.urls().len(), 3);
    assert!(state.refresh_crawler_fixture(true));
    wait(&mut state);
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.urls().len(), 3);
    assert_eq!(
        state.status,
        FeedStatus::CrawlerNotDue {
            retry_after_millis: 120_000
        }
    );
    stop(&mut state);
}

#[test]
fn discovery_refreshes_from_topstories_with_deduplication_and_request_limit() {
    let getter = TestGet::new(b"[303,301,303,302,304,305,306,307]");
    let mut state = State::default();
    let now = test_scene(&mut state, getter.clone());
    wait(&mut state);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(ids(&state).len(), 5);
    assert_eq!(
        getter.urls(),
        [
            vec![TOP_URL.to_owned()],
            [303, 301, 302, 304, 305]
                .into_iter()
                .map(item_url)
                .collect()
        ]
        .concat()
    );
    getter.set_top(b"[308,302]");
    advance(&now);
    assert!(state.refresh_crawler_fixture(true));
    wait(&mut state);
    assert_eq!(ids(&state).len(), 2);
    assert!(ids(&state).contains(&"308".to_owned()));
    assert!(ids(&state).contains(&"302".to_owned()));
    assert_eq!(
        &getter.urls()[6..],
        [TOP_URL.to_owned(), item_url(308), item_url(302)]
    );
    getter.set_top(b"[]");
    advance(&now);
    assert!(state.refresh_crawler_fixture(true));
    wait(&mut state);
    assert!(state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::Refreshed);
    stop(&mut state);
}

#[test]
fn failures_keep_previous_feed_and_retry_uses_discovery_again() {
    let getter = TestGet::new(b"[301]");
    let mut state = State::default();
    let now = test_scene(&mut state, getter.clone());
    wait(&mut state);
    let previous = state.feed_items.clone();
    for (top, response) in [
        (b"{bad".as_slice(), None),
        (b"[999]".as_slice(), None),
        (b"[302]".as_slice(), Some(CrawlerHttpResponse::status(503, item_url(302), b""))),
        (b"[302]".as_slice(), Some(CrawlerHttpResponse::ok(item_url(302),
            br#"{"id":301,"type":"story","title":"Wrong","url":"https://example.test/wrong","time":1797735000}"#))),
        (b"[302]".as_slice(), Some(CrawlerHttpResponse::ok(item_url(302), b"{bad"))),
    ] {
        getter.set_top(top);
        let mut overrides = getter.overrides.lock().unwrap_or_else(PoisonError::into_inner);
        overrides.clear();
        if let Some(response) = response { overrides.insert(item_url(302), response); }
        drop(overrides);
        advance(&now);
        assert!(state.refresh_crawler_fixture(true));
        wait(&mut state);
        assert_eq!(state.feed_items, previous);
        assert!(matches!(state.status, FeedStatus::RemoteDegraded(_) | FeedStatus::CrawlerError(_)));
    }
    getter
        .overrides
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    getter.set_top(b"[302]");
    advance(&now);
    assert!(state.refresh_crawler_fixture(true));
    wait(&mut state);
    assert_eq!(ids(&state), ["302"]);
    assert_eq!(state.status, FeedStatus::Refreshed);
    stop(&mut state);
}

#[derive(Debug)]
struct BlockTop {
    inner: Arc<TestGet>,
    url: String,
    entered: Sender<()>,
    release: Mutex<Receiver<()>>,
}

impl CrawlerGet for BlockTop {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        if endpoint.url == self.url {
            self.entered.send(()).expect("test observes entry");
            self.release
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv()
                .expect("test releases GET");
        }
        self.inner.get(request_id, endpoint, validators)
    }
    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

#[test]
fn cancelled_discovery_never_starts_items_or_replaces_the_feed() {
    let inner = TestGet::new(b"[301,302]");
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let getter = Arc::new(BlockTop {
        inner: inner.clone(),
        url: TOP_URL.to_owned(),
        entered: entered_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = State::default();
    test_scene(&mut state, getter);
    entered_rx
        .recv_timeout(WAIT)
        .expect("discovery GET started");
    state.cancel_crawler_refresh();
    release_tx.send(()).expect("release GET");
    assert!(
        !state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("late result arrives")
    );
    assert!(state.feed_items.is_empty());
    assert_eq!(inner.urls(), [TOP_URL]);
    stop(&mut state);
}

#[test]
fn cancellation_during_an_item_stops_the_remaining_requests() {
    let inner = TestGet::new(b"[301,302]");
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let getter = Arc::new(BlockTop {
        inner: inner.clone(),
        url: item_url(301),
        entered: entered_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = State::default();
    test_scene(&mut state, getter);
    entered_rx
        .recv_timeout(WAIT)
        .expect("first item GET started");
    state.cancel_crawler_refresh();
    release_tx.send(()).expect("release GET");
    assert!(
        !state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("late result arrives")
    );
    assert!(state.feed_items.is_empty());
    assert_eq!(inner.urls(), [TOP_URL.to_owned(), item_url(301)]);
    stop(&mut state);
}

#[test]
fn discovery_cannot_authorize_an_opted_out_item() {
    let getter = TestGet::new(b"[301,302]");
    let mut endpoints = requests(getter.clone()).expect("synthetic endpoints register");
    let item = endpoints
        .iter_mut()
        .find(|request| request.endpoint_id == "item-302")
        .expect("item is registered");
    item.runtime
        .registry_mut()
        .opt_out(SOURCE, "item-302")
        .expect("opt out");
    let request_ids = (1..=endpoints.len() as u64).collect::<Vec<_>>();
    assert!(
        execute_discovery(
            &mut endpoints,
            &request_ids,
            &std::sync::atomic::AtomicBool::new(false),
            OBSERVED_AT,
            &mut None,
        )
        .is_err()
    );
    assert_eq!(getter.urls(), [TOP_URL.to_owned(), item_url(301)]);
}

#[test]
fn invalid_discovery_responses_never_start_items() {
    for response in [
        CrawlerHttpResponse::status(503, TOP_URL, b"unavailable"),
        CrawlerHttpResponse::ok("http://127.0.0.1/private", b"[301]"),
        CrawlerHttpResponse::ok(TOP_URL, b"[0]"),
        CrawlerHttpResponse::ok(TOP_URL, vec![b' '; 2 * 1024 * 1024 + 1]),
    ] {
        let getter = TestGet::new(b"[301]");
        getter
            .overrides
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(TOP_URL.to_owned(), response);
        let mut state = State::default();
        test_scene(&mut state, getter.clone());
        wait(&mut state);
        assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
        assert!(state.feed_items.is_empty());
        assert_eq!(getter.urls(), [TOP_URL]);
        stop(&mut state);
    }
}

#[path = "refresh_state_tests.rs"]
mod refresh_state_tests;
