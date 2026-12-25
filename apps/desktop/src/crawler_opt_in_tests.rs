use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{QuitReason, QuitResponse, Tx};
use siftivra_core::feed::FeedItem;
use siftivra_crawler::{
    CrawlerEndpoint, CrawlerHttpResponse, ResponseValidators, SourceRightsStatus,
};
use siftivra_crawler_transport::{CrawlerGet, CrawlerRequestId, TransportError};

use super::*;
use crate::crawler_worker::tests::join_worker_for_test;
use crate::state::on_quit_request_with_reason;

const WORKER_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Eq, PartialEq)]
struct GetCall {
    request_id: Option<CrawlerRequestId>,
    url: String,
}

#[derive(Debug)]
struct MockGet {
    response: CrawlerHttpResponse,
    calls: Arc<Mutex<Vec<GetCall>>>,
    entered: Option<Sender<GetCall>>,
    release: Option<Mutex<Receiver<()>>>,
}

struct BlockingMock {
    getter: Arc<dyn CrawlerGet>,
    calls: Arc<Mutex<Vec<GetCall>>>,
    entered: Receiver<GetCall>,
    release: Sender<()>,
}

impl MockGet {
    fn immediate(response: CrawlerHttpResponse) -> (Arc<dyn CrawlerGet>, Arc<Mutex<Vec<GetCall>>>) {
        let calls = Arc::new(Mutex::new(Vec::new()));
        (
            Arc::new(Self {
                response,
                calls: Arc::clone(&calls),
                entered: None,
                release: None,
            }),
            calls,
        )
    }

    fn blocking(response: CrawlerHttpResponse) -> BlockingMock {
        let calls = Arc::new(Mutex::new(Vec::new()));
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        BlockingMock {
            getter: Arc::new(Self {
                response,
                calls: Arc::clone(&calls),
                entered: Some(entered_tx),
                release: Some(Mutex::new(release_rx)),
            }),
            calls,
            entered: entered_rx,
            release: release_tx,
        }
    }
}

impl CrawlerGet for MockGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        _validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let call = GetCall {
            request_id,
            url: endpoint.url.clone(),
        };
        self.calls
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(call.clone());
        if let Some(entered) = &self.entered {
            let _ = entered.send(call);
        }
        if let Some(release) = &self.release {
            release
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .recv()
                .expect("test releases the mock GET");
        }
        Ok(self.response.clone())
    }

    // This mock does not interrupt the GET. Tests verify RefreshGate fencing
    // instead of claiming that mock transport cancellation stopped the call.
    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn response(body: &[u8]) -> CrawlerHttpResponse {
    CrawlerHttpResponse::ok(SYNTHETIC_ENDPOINT_URL, body)
}

fn previous_item() -> FeedItem {
    FeedItem::new(
        "previous-item",
        "Previous article",
        "https://fixture.example/articles/previous",
        "2026-12-19T02:20:00Z",
        "previous-source",
    )
}

fn state_with_previous_feed() -> State {
    State {
        feed_items: vec![previous_item()],
        status: FeedStatus::Refreshed,
        refreshed: true,
        ..State::default()
    }
}

fn begin_refresh(state: &mut State, getter: Arc<dyn CrawlerGet>) {
    let runtime = synthetic_runtime_with_getter(getter).expect("approved mock runtime");
    state.begin_crawler_refresh(
        runtime,
        "synthetic-rss",
        "release-fixture",
        SYNTHETIC_NOW_MILLIS,
        SYNTHETIC_OBSERVED_AT_MILLIS,
    );
}

fn stop_and_reap(state: &mut State) -> (crate::crawler_worker::TaskId, bool) {
    state.prepare_crawler_quit();
    let worker = state
        .crawler_worker
        .take()
        .expect("crawler worker remains State-owned");
    join_worker_for_test(worker, WORKER_WAIT).expect("worker terminal and join arrive")
}

#[test]
fn approved_endpoint_requires_review_and_exact_opt_in_before_schedule() {
    let mut source = SourcePolicy::new("synthetic-rss", "Synthetic RSS");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "synthetic-rss",
            "release-fixture",
            SYNTHETIC_ENDPOINT_URL,
            CrawlerSourceKind::Rss,
        ))
        .expect("synthetic endpoint policy is valid");
    let mut registry = SourceRegistry::default();
    registry
        .register(source)
        .expect("synthetic source is valid");

    assert!(matches!(
        registry.endpoint_for_schedule("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS,),
        Err(siftivra_crawler::RegistryError::RightsNotApproved { .. })
    ));
    registry
        .transition_status("synthetic-rss", SourceRightsStatus::Reviewed)
        .expect("review transition is valid");
    registry
        .transition_status("synthetic-rss", SourceRightsStatus::Approved)
        .expect("approval transition is valid");
    assert!(matches!(
        registry.endpoint_for_schedule("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS,),
        Err(siftivra_crawler::RegistryError::NotOptedIn { .. })
    ));
    registry
        .opt_in("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS)
        .expect("explicit opt-in is valid");
    let endpoint = registry
        .endpoint_for_schedule("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS)
        .expect("approved opted-in endpoint is schedulable");
    assert_eq!(endpoint.source_id, "synthetic-rss");
    assert_eq!(endpoint.endpoint_id, "release-fixture");
}

#[test]
fn synthetic_scene_enters_loading_then_projects_mock_rss_into_feed() {
    let (getter, calls) = MockGet::immediate(response(SYNTHETIC_RSS));
    let mut state = State::default();
    crawler_opt_in_fixture_scene_with_getter(&mut state, getter);

    assert_eq!(state.status, FeedStatus::CrawlerLoading);
    assert!(state.feed_items.is_empty());
    assert_eq!(state.crawler_catalog[0].label, "Synthetic RSS");
    assert_eq!(state.crawler_catalog[0].source_id, "synthetic-rss");
    assert_eq!(state.workspace, Workspace::Feed);

    assert!(
        state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("worker publishes RSS result")
    );
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items.len(), 1);
    assert_eq!(state.feed_items[0].id, "synthetic-rss-1");
    assert_eq!(
        state.feed_items[0].title,
        "Collected from a synthetic RSS source"
    );
    assert!(state.feed_items[0].source_ids.contains("synthetic-rss"));
    assert_eq!(state.source_options[0].id, "synthetic-rss");
    let calls = calls
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].url, SYNTHETIC_ENDPOINT_URL);
    assert!(calls[0].request_id.is_some());
    let (_, reaped) = stop_and_reap(&mut state);
    assert!(reaped);
}

#[test]
fn refresh_button_reuses_the_single_rss_source() {
    let (getter, calls) = MockGet::immediate(response(SYNTHETIC_RSS));
    let mut state = State::default();
    let now = Arc::new(std::sync::atomic::AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let clock = Arc::clone(&now);
    crawler_opt_in_fixture_scene_with_clock(&mut state, getter, move || {
        clock.load(std::sync::atomic::Ordering::Acquire)
    });
    assert!(state.wait_and_poll_crawler_worker(WORKER_WAIT).unwrap());
    now.store(
        SYNTHETIC_NOW_MILLIS + 120_000,
        std::sync::atomic::Ordering::Release,
    );
    state.selected_source = "synthetic-rss".to_owned();
    let previous = state.feed_items.clone();
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("refresh");
    runtime.frame(0.0);
    assert!(
        runtime
            .state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .unwrap()
    );
    assert_eq!(runtime.state.selected_source, "synthetic-rss");
    assert_eq!(runtime.state.source_options[0].id, "synthetic-rss");
    assert_eq!(runtime.state.feed_items, previous);
    let calls = calls.lock().unwrap();
    assert_eq!(calls.len(), 2);
    assert!(calls.iter().all(|call| call.url == SYNTHETIC_ENDPOINT_URL));
    assert_ne!(calls[0].request_id, calls[1].request_id);
    drop(calls);
    assert!(stop_and_reap(&mut runtime.state).1);
}

#[test]
fn empty_result_clears_feed_while_http_and_parse_errors_keep_previous_feed() {
    let empty = b"<rss version=\"2.0\"><channel/></rss>";
    let (getter, _) = MockGet::immediate(response(empty));
    let mut empty_state = state_with_previous_feed();
    begin_refresh(&mut empty_state, getter);
    assert!(
        empty_state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("empty RSS result arrives")
    );
    assert!(empty_state.feed_items.is_empty());
    assert_eq!(empty_state.status, FeedStatus::Refreshed);
    assert!(stop_and_reap(&mut empty_state).1);

    let http_error = CrawlerHttpResponse::status(503, SYNTHETIC_ENDPOINT_URL, b"unavailable");
    let (getter, _) = MockGet::immediate(http_error);
    let mut failed_state = state_with_previous_feed();
    let previous = failed_state.feed_items.clone();
    begin_refresh(&mut failed_state, getter);
    assert!(
        failed_state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("HTTP error result arrives")
    );
    assert_eq!(failed_state.feed_items, previous);
    let FeedStatus::RemoteDegraded(degraded) = &failed_state.status else {
        panic!("HTTP status must be a degraded result");
    };
    assert_eq!(degraded.items, previous);
    assert_eq!(
        degraded.errors[0].code.as_deref(),
        Some("CRAWLER_UNREACHABLE")
    );
    assert!(stop_and_reap(&mut failed_state).1);

    let (getter, _) = MockGet::immediate(response(b"<broken"));
    let mut parse_state = state_with_previous_feed();
    let previous = parse_state.feed_items.clone();
    begin_refresh(&mut parse_state, getter);
    assert!(
        parse_state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("parse error result arrives")
    );
    assert_eq!(parse_state.feed_items, previous);
    assert!(matches!(parse_state.status, FeedStatus::RemoteDegraded(_)));
    assert!(stop_and_reap(&mut parse_state).1);
}

#[test]
fn queue_full_is_reported_and_superseded_successes_cannot_replace_feed() {
    let blocking = MockGet::blocking(response(SYNTHETIC_RSS));
    let BlockingMock {
        getter,
        calls,
        entered,
        release,
    } = blocking;
    let mut state = state_with_previous_feed();
    let previous = state.feed_items.clone();
    begin_refresh(&mut state, Arc::clone(&getter));
    entered
        .recv_timeout(WORKER_WAIT)
        .expect("first mock GET starts");
    begin_refresh(&mut state, Arc::clone(&getter));
    assert_eq!(state.crawler_controls.len(), 2);
    begin_refresh(&mut state, getter);
    assert!(matches!(
        &state.status,
        FeedStatus::CrawlerError(error) if error.contains("queue is full")
    ));
    assert_eq!(state.crawler_controls.len(), 2);

    release.send(()).expect("release first mock GET");
    assert!(
        !state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("superseded first result arrives")
    );
    assert!(
        !state
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("cancelled queued request reports its result")
    );
    assert!(matches!(
        entered.try_recv(),
        Err(mpsc::TryRecvError::Empty | mpsc::TryRecvError::Disconnected)
    ));
    assert_eq!(state.feed_items, previous);
    assert_eq!(
        calls
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .len(),
        1
    );
    assert!(stop_and_reap(&mut state).1);
}

#[test]
fn cancellation_before_completion_fences_result_and_late_cancel_keeps_accepted_feed() {
    let BlockingMock {
        getter,
        entered,
        release,
        ..
    } = MockGet::blocking(response(SYNTHETIC_RSS));
    let mut cancelled = state_with_previous_feed();
    let previous = cancelled.feed_items.clone();
    begin_refresh(&mut cancelled, getter);
    entered.recv_timeout(WORKER_WAIT).expect("mock GET starts");
    cancelled.cancel_crawler_refresh();
    release.send(()).expect("release cancelled mock GET");
    assert!(
        !cancelled
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("cancelled response arrives")
    );
    assert_eq!(cancelled.feed_items, previous);
    assert!(stop_and_reap(&mut cancelled).1);

    let (getter, _) = MockGet::immediate(response(SYNTHETIC_RSS));
    let mut completed = state_with_previous_feed();
    begin_refresh(&mut completed, getter);
    assert!(
        completed
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("valid response arrives")
    );
    let accepted = completed.feed_items.clone();
    completed.cancel_crawler_refresh();
    assert_eq!(completed.feed_items, accepted);
    assert_eq!(completed.status, FeedStatus::Refreshed);
    assert!(stop_and_reap(&mut completed).1);
}

#[test]
fn session_end_before_first_poll_is_nonblocking_and_reopen_uses_a_new_task() {
    let BlockingMock {
        getter,
        entered,
        release,
        ..
    } = MockGet::blocking(response(SYNTHETIC_RSS));
    let mut state = State::default();
    crawler_opt_in_fixture_scene_with_getter(&mut state, getter);
    let first_task = state
        .crawler_worker
        .as_ref()
        .expect("scene starts worker before first poll")
        .task_id();
    entered.recv_timeout(WORKER_WAIT).expect("mock GET starts");

    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::SessionEnd, &mut Tx::default()),
        QuitResponse::Quit
    );
    assert!(state.crawler_worker.is_none());
    assert_eq!(
        state.crawler_supervisor.unreaped_task_snapshot(),
        vec![(first_task, false)]
    );
    release
        .send(())
        .expect("release mock GET after nonblocking quit");
    assert_eq!(
        state.crawler_supervisor.reap_unreaped_for_test(),
        Some((first_task, true))
    );

    let (getter, _) = MockGet::immediate(response(SYNTHETIC_RSS));
    let mut reopened = State {
        crawler_supervisor: state.crawler_supervisor.clone(),
        ..State::default()
    };
    crawler_opt_in_fixture_scene_with_getter(&mut reopened, getter);
    let second_task = reopened
        .crawler_worker
        .as_ref()
        .expect("reopened scene starts a new worker")
        .task_id();
    assert_ne!(first_task, second_task);
    assert!(
        reopened
            .wait_and_poll_crawler_worker(WORKER_WAIT)
            .expect("reopened worker returns RSS")
    );
    assert!(reopened.feed_items[0].source_ids.contains("synthetic-rss"));
    assert!(stop_and_reap(&mut reopened).1);
}
