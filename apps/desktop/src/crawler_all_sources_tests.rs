use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::crawler_batch::MAX_ENDPOINTS_PER_REFRESH;
use crate::crawler_worker::tests::join_worker_for_test;
use crate::feed::ALL_SOURCES;

#[path = "crawler_all_sources_tests/discover_entry.rs"]
mod discover_entry;
#[path = "crawler_all_sources_tests/refresh_state.rs"]
mod refresh_state;
#[path = "crawler_all_sources_tests/source_selection.rs"]
mod source_selection;

const WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Debug, Eq, PartialEq)]
struct Call {
    url: String,
    request_id: Option<CrawlerRequestId>,
}

#[derive(Debug)]
struct RecordingGet {
    calls: Mutex<Vec<Call>>,
    overrides: Mutex<BTreeMap<String, CrawlerHttpResponse>>,
}

impl RecordingGet {
    fn new(overrides: BTreeMap<String, CrawlerHttpResponse>) -> Arc<Self> {
        Arc::new(Self {
            calls: Mutex::new(Vec::new()),
            overrides: Mutex::new(overrides),
        })
    }

    fn calls(&self) -> Vec<Call> {
        self.calls
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }
}

impl CrawlerGet for RecordingGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        self.calls
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(Call {
                url: endpoint.url.clone(),
                request_id,
            });
        if let Some(response) = self.overrides.lock().unwrap().get(&endpoint.url) {
            return Ok(response.clone());
        }
        SyntheticSourcesGet.get(request_id, endpoint, validators)
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
}

#[derive(Debug)]
struct BlockingGet {
    inner: Arc<RecordingGet>,
    entered: Sender<()>,
    release: Mutex<Receiver<()>>,
}

impl CrawlerGet for BlockingGet {
    fn get(
        &self,
        request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        if endpoint.url == SYNTHETIC_ENDPOINTS[0].url {
            let _ = self.entered.send(());
            self.release
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .recv()
                .expect("test releases the blocked GET");
        }
        self.inner.get(request_id, endpoint, validators)
    }

    // The mock deliberately ignores cancellation. The worker must still stop
    // before starting another endpoint and the UI must reject its old result.
    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn stop_and_reap(state: &mut State) {
    state.prepare_crawler_quit();
    let worker = state.crawler_worker.take().expect("State owns the worker");
    assert!(join_worker_for_test(worker, WAIT).expect("worker exits").1);
}

fn previous_state() -> State {
    State {
        feed_items: vec![FeedItem::new(
            "previous",
            "Previous article",
            "https://fixture.example/previous",
            "2026-12-19T00:00:00Z",
            "previous-source",
        )],
        status: FeedStatus::Refreshed,
        refreshed: true,
        ..State::default()
    }
}

fn override_response(url: &str, response: CrawlerHttpResponse) -> Arc<RecordingGet> {
    RecordingGet::new(BTreeMap::from([(url.to_owned(), response)]))
}

#[test]
fn all_source_fixture_uses_every_rust_adapter_and_unique_ids() {
    let items = load_all_crawler_fixture_items().expect("all source fixture should load");
    assert_eq!(items.len(), 6);
    let sources = items
        .iter()
        .flat_map(|item| item.source_ids.iter().map(String::as_str))
        .collect::<BTreeSet<_>>();
    assert_eq!(
        sources,
        BTreeSet::from([
            "hackernews",
            "rust-blog",
            "rust-blog-inside-rust",
            "github-release",
            "github-commit",
        ])
    );
    let ids = items
        .iter()
        .map(|item| item.id.as_str())
        .collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), items.len());
}

#[test]
fn all_source_scene_collects_each_endpoint_then_applies_one_feed() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert_eq!(state.status, FeedStatus::CrawlerLoading);
    assert!(state.feed_items.is_empty());

    assert!(
        state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("batch result arrives")
    );
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(
        state.feed_items,
        load_all_crawler_fixture_items().expect("fixture loads")
    );
    assert_eq!(state.selected_source, ALL_SOURCES);
    assert_eq!(state.source_options.len(), 5);
    assert_eq!(
        state.selected_item.as_deref(),
        state.feed_items.first().map(|item| item.id.as_str())
    );
    let calls = getter.calls();
    assert_eq!(calls.len(), SYNTHETIC_ENDPOINTS.len());
    assert_eq!(
        calls
            .iter()
            .map(|call| call.url.as_str())
            .collect::<Vec<_>>(),
        SYNTHETIC_ENDPOINTS
            .iter()
            .map(|endpoint| endpoint.url)
            .collect::<Vec<_>>()
    );
    let ids = calls
        .iter()
        .map(|call| call.request_id.expect("request has an ID"))
        .collect::<BTreeSet<_>>();
    assert_eq!(ids.len(), calls.len());
    stop_and_reap(&mut state);
}

#[test]
fn empty_endpoint_contributes_no_articles_and_all_empty_clears_feed() {
    let url = SYNTHETIC_ENDPOINTS[2].url;
    let getter = override_response(
        url,
        CrawlerHttpResponse::ok(url, b"<rss version=\"2.0\"><channel/></rss>"),
    );
    let mut state = previous_state();
    all_sources_scene_with_getter(&mut state, getter);
    assert!(
        state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("batch result arrives")
    );
    assert_eq!(state.feed_items.len(), 5);
    assert!(
        state
            .feed_items
            .iter()
            .all(|item| !item.source_ids.contains("rust-blog"))
    );
    stop_and_reap(&mut state);

    let overrides = SYNTHETIC_ENDPOINTS
        .iter()
        .map(|endpoint| {
            let body: &[u8] = match endpoint.kind {
                CrawlerSourceKind::HackerNews => b"null",
                CrawlerSourceKind::Rss => b"<rss version=\"2.0\"><channel/></rss>",
                CrawlerSourceKind::Atom => b"<feed xmlns=\"http://www.w3.org/2005/Atom\"/>",
                _ => b"[]",
            };
            (
                endpoint.url.to_owned(),
                CrawlerHttpResponse::ok(endpoint.url, body),
            )
        })
        .collect();
    let mut state = previous_state();
    all_sources_scene_with_getter(&mut state, RecordingGet::new(overrides));
    assert!(
        state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("empty batch arrives")
    );
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert!(state.feed_items.is_empty());
    stop_and_reap(&mut state);
}

#[test]
fn endpoint_and_batch_failures_retain_the_previous_feed() {
    let cases = [
        (
            SYNTHETIC_ENDPOINTS[2].url,
            CrawlerHttpResponse::status(503, SYNTHETIC_ENDPOINTS[2].url, b"unavailable"),
            "CRAWLER_UNREACHABLE",
            Some("rust-blog"),
        ),
        (
            SYNTHETIC_ENDPOINTS[2].url,
            CrawlerHttpResponse::ok(SYNTHETIC_ENDPOINTS[2].url, b"<broken"),
            "CRAWLER_INVALID_PAYLOAD",
            Some("rust-blog"),
        ),
        (
            SYNTHETIC_ENDPOINTS[1].url,
            CrawlerHttpResponse::ok(SYNTHETIC_ENDPOINTS[1].url, br#"{"id":301,"type":"story","title":"Conflicting URL","url":"https://example.test/conflict","time":1797735000}"#),
            "CRAWLER_BATCH_INVALID",
            None,
        ),
        (
            SYNTHETIC_ENDPOINTS[1].url,
            CrawlerHttpResponse::ok(SYNTHETIC_ENDPOINTS[1].url, br#"{"id":301,"type":"story","title":"Conflicting title","url":"https://example.test/articles/hackernews-bounded","time":1797735000}"#),
            "CRAWLER_BATCH_INVALID",
            None,
        ),
    ];
    for (url, response, code, source_id) in cases {
        let mut state = previous_state();
        let previous = state.feed_items.clone();
        all_sources_scene_with_getter(&mut state, override_response(url, response));
        assert_eq!(state.feed_items, previous);
        assert!(
            state
                .wait_and_poll_crawler_worker(WAIT)
                .expect("failed batch arrives")
        );
        assert_eq!(state.feed_items, previous);
        let FeedStatus::RemoteDegraded(degraded) = &state.status else {
            panic!("failure must be visible as a degraded result");
        };
        assert_eq!(degraded.items, previous);
        assert_eq!(degraded.errors[0].code.as_deref(), Some(code));
        assert_eq!(degraded.errors[0].source_id.as_deref(), source_id);
        stop_and_reap(&mut state);
    }
}

#[test]
fn identical_articles_from_two_endpoints_of_one_source_are_deduplicated() {
    let url = SYNTHETIC_ENDPOINTS[1].url;
    let getter = override_response(url, CrawlerHttpResponse::ok(url, HACKERNEWS_ITEM_301));
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter);
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items.len(), 5);
    let article = state
        .feed_items
        .iter()
        .find(|item| item.id == "301")
        .unwrap();
    assert_eq!(
        article.source_ids,
        BTreeSet::from(["hackernews".to_owned()])
    );
    state.selected_source = "hackernews".to_owned();
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items.len(), 5);
    stop_and_reap(&mut state);
}

#[test]
fn superseded_batch_stops_before_later_endpoints_and_only_latest_result_applies() {
    let first = RecordingGet::new(BTreeMap::new());
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let blocking = Arc::new(BlockingGet {
        inner: Arc::clone(&first),
        entered: entered_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = previous_state();
    let previous = state.feed_items.clone();
    all_sources_scene_with_getter(&mut state, blocking);
    entered_rx
        .recv_timeout(WAIT)
        .expect("first endpoint starts");

    let url = SYNTHETIC_ENDPOINTS[2].url;
    let latest = override_response(
        url,
        CrawlerHttpResponse::ok(url, b"<rss version=\"2.0\"><channel/></rss>"),
    );
    all_sources_scene_with_getter(&mut state, latest.clone());
    release_tx.send(()).expect("release superseded GET");
    assert!(
        !state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("old result arrives")
    );
    assert_eq!(state.feed_items, previous);
    assert!(
        state
            .wait_and_poll_crawler_worker(WAIT)
            .expect("latest result arrives")
    );
    assert_eq!(state.feed_items.len(), 5);
    assert_eq!(first.calls().len(), 1);
    assert_eq!(latest.calls().len(), 6);
    stop_and_reap(&mut state);
}

#[test]
fn batch_rejects_seven_endpoints_without_starting_or_changing_feed() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut endpoints = synthetic_endpoint_requests(getter.clone()).expect("synthetic runtimes");
    assert_eq!(endpoints.len(), MAX_ENDPOINTS_PER_REFRESH);
    endpoints.push(endpoints[0].clone());
    let mut state = previous_state();
    let previous = state.feed_items.clone();
    state.begin_crawler_batch_refresh(endpoints, OBSERVED_AT_MILLIS, false);
    assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
    assert_eq!(state.feed_items, previous);
    assert!(state.crawler_worker.is_none());
    assert!(getter.calls().is_empty());
}

fn press_refresh(runtime: &mut rune::Runtime<State>) {
    runtime.frame(0.0);
    runtime.click("refresh");
    runtime.frame(0.0);
}

#[test]
fn refresh_button_keeps_selected_source_directory_and_other_articles() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let original = state.feed_items.clone();
    state.selected_source = "rust-blog".to_owned();
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    let url = SYNTHETIC_ENDPOINTS[2].url;
    getter.overrides.lock().unwrap().insert(
        url.to_owned(),
        CrawlerHttpResponse::ok(url, b"<rss version=\"2.0\"><channel/></rss>"),
    );
    press_refresh(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::CrawlerLoading);
    assert!(runtime.state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(runtime.state.selected_source, "rust-blog");
    assert_eq!(runtime.state.source_options.len(), 5);
    assert_eq!(runtime.state.feed_items.len(), 5);
    assert!(
        runtime
            .state
            .feed_items
            .iter()
            .all(|item| !item.source_ids.contains("rust-blog"))
    );
    assert_eq!(getter.calls().last().unwrap().url, url);

    getter.overrides.lock().unwrap().remove(url);
    press_refresh(&mut runtime);
    assert!(runtime.state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(runtime.state.feed_items.len(), 6);
    assert_eq!(runtime.state.selected_source, "rust-blog");
    assert_eq!(getter.calls().len(), 8);
    assert_eq!(getter.calls()[7].url, url);
    assert_eq!(runtime.state.source_options.len(), 5);
    assert_eq!(original.len(), runtime.state.feed_items.len());
    stop_and_reap(&mut runtime.state);
}

#[test]
fn selected_hackernews_refresh_keeps_both_endpoints_and_rejects_ambiguous_304() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let previous = state.feed_items.clone();
    state.selected_source = "hackernews".to_owned();
    let url = SYNTHETIC_ENDPOINTS[0].url;
    getter
        .overrides
        .lock()
        .unwrap()
        .insert(url.to_owned(), CrawlerHttpResponse::status(304, url, b""));
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, previous);
    assert_eq!(state.selected_source, "hackernews");
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    getter.overrides.lock().unwrap().remove(url);
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let calls = getter.calls();
    assert_eq!(calls[calls.len() - 2].url, SYNTHETIC_ENDPOINTS[0].url);
    assert_eq!(calls[calls.len() - 1].url, SYNTHETIC_ENDPOINTS[1].url);
    assert_eq!(state.source_options.len(), 5);
    stop_and_reap(&mut state);
}

#[test]
fn selected_source_failure_and_not_modified_preserve_the_previous_feed() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let previous = state.feed_items.clone();
    state.selected_source = "rust-blog".to_owned();
    let url = SYNTHETIC_ENDPOINTS[2].url;
    for response in [
        CrawlerHttpResponse::status(503, url, b"unavailable"),
        CrawlerHttpResponse::status(304, url, b""),
    ] {
        getter
            .overrides
            .lock()
            .unwrap()
            .insert(url.to_owned(), response);
        assert!(state.refresh_crawler_fixture(false));
        assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
        assert_eq!(state.feed_items, previous);
        assert_eq!(state.selected_source, "rust-blog");
        assert_eq!(state.source_options.len(), 5);
        assert_eq!(getter.calls().last().unwrap().url, url);
    }
    assert_eq!(getter.calls().len(), 8);
    stop_and_reap(&mut state);
}

#[test]
fn not_modified_requires_a_snapshot_and_preserves_a_successful_empty_source() {
    let url = SYNTHETIC_ENDPOINTS[2].url;
    let getter = RecordingGet::new(BTreeMap::from([(
        url.to_owned(),
        CrawlerHttpResponse::status(304, url, b""),
    )]));
    let mut state = previous_state();
    let previous = state.feed_items.clone();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let FeedStatus::RemoteDegraded(degraded) = &state.status else {
        panic!("a 304 without a snapshot must fail");
    };
    assert_eq!(
        degraded.errors[0].code.as_deref(),
        Some("CRAWLER_NOT_MODIFIED_WITHOUT_SNAPSHOT")
    );
    assert_eq!(state.feed_items, previous);

    getter.overrides.lock().unwrap().insert(
        url.to_owned(),
        CrawlerHttpResponse::ok(url, b"<rss version=\"2.0\"><channel/></rss>"),
    );
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    state.selected_source = "rust-blog".to_owned();
    getter
        .overrides
        .lock()
        .unwrap()
        .insert(url.to_owned(), CrawlerHttpResponse::status(304, url, b""));
    let previous = state.feed_items.clone();
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items, previous);
    stop_and_reap(&mut state);
}

#[test]
fn workspace_return_restores_fixture_and_late_results_cannot_cross_to_remote() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let previous = state.feed_items.clone();
    let url = SYNTHETIC_ENDPOINTS[2].url;
    getter.overrides.lock().unwrap().insert(
        url.to_owned(),
        CrawlerHttpResponse::status(503, url, b"unavailable"),
    );
    state.discover_fixture();
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.status, FeedStatus::CrawlerLoading);
    assert_eq!(state.feed_items, previous);
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.source_options.len(), 5);
    assert_eq!(state.feed_items, previous);
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    assert_eq!(state.selected_source, ALL_SOURCES);

    assert!(state.refresh_crawler_fixture(false));
    state.begin_remote_refresh_with(|_| Ok(Vec::new()));
    assert!(state.crawler_fixture.is_none());
    assert!(!state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert!(!state.refresh_crawler_fixture(false));
    stop_and_reap(&mut state);
}

#[test]
fn clearing_a_representative_source_restores_the_other_sources_metadata() {
    let hn_url = SYNTHETIC_ENDPOINTS[0].url;
    let rust_url = SYNTHETIC_ENDPOINTS[2].url;
    let shared = "https://example.test/shared";
    let hn = br#"{"id":301,"type":"story","title":"Hacker News title","url":"https://example.test/shared","time":1797736000}"#;
    let rust = br#"<rss version="2.0"><channel><item><guid>301</guid><title>Rust source title</title><link>https://example.test/shared</link><pubDate>2026-12-19T00:00:00Z</pubDate></item></channel></rss>"#;
    let getter = RecordingGet::new(BTreeMap::from([
        (hn_url.to_owned(), CrawlerHttpResponse::ok(hn_url, hn)),
        (rust_url.to_owned(), CrawlerHttpResponse::ok(rust_url, rust)),
    ]));
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let shared_item = state
        .feed_items
        .iter()
        .find(|item| item.url == shared)
        .unwrap();
    assert_eq!(shared_item.title, "Hacker News title");
    assert!(shared_item.source_ids.contains("rust-blog"));
    let mut overrides = getter.overrides.lock().unwrap();
    overrides.insert(hn_url.to_owned(), CrawlerHttpResponse::ok(hn_url, b"null"));
    overrides.insert(
        SYNTHETIC_ENDPOINTS[1].url.to_owned(),
        CrawlerHttpResponse::ok(SYNTHETIC_ENDPOINTS[1].url, b"null"),
    );
    drop(overrides);
    state.selected_source = "hackernews".to_owned();
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let shared_item = state
        .feed_items
        .iter()
        .find(|item| item.url == shared)
        .unwrap();
    assert_eq!(shared_item.title, "Rust source title");
    assert_eq!(shared_item.id, "301");
    assert_eq!(shared_item.source_ids.len(), 1);
    stop_and_reap(&mut state);
}
