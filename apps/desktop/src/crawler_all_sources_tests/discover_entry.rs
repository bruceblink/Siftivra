use super::*;

#[test]
fn crawler_completion_is_polled_without_an_app_wake() {
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let getter = Arc::new(BlockingGet {
        inner: RecordingGet::new(BTreeMap::new()),
        entered: entered_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter);
    entered_rx.recv_timeout(WAIT).unwrap();
    // No setup callback installs a waker in this runtime.
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::default(),
    );
    runtime.poll = Some(crate::state::poll);
    runtime.frame(0.0);
    assert!(runtime.wake_deadline().is_some());
    release_tx.send(()).unwrap();
    let deadline = std::time::Instant::now() + WAIT;
    while !runtime.state.crawler_waker_ready() {
        assert!(std::time::Instant::now() < deadline);
        std::thread::yield_now();
    }
    runtime.frame(0.11);
    assert_eq!(runtime.state.status, FeedStatus::Refreshed);
    stop_and_reap(&mut runtime.state);
}

#[test]
fn discover_hackernews_uses_current_ids_and_rejects_unregistered_items() {
    use crate::crawler_batch::{CrawlerRefreshScope, DiscoveryMode};
    use std::sync::atomic::{AtomicU64, Ordering};

    let getter = RecordingGet::new(BTreeMap::new());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let clock = Arc::clone(&now);
    let mut state = State::default();
    state.install_crawler_fixture_mode(
        mock_source_requests_with_getter(getter.clone()).unwrap(),
        OBSERVED_AT_MILLIS,
        false,
        DiscoveryMode::MixedHackerNews,
        Some(Arc::new(CrawlerRefreshScope::new(move || {
            clock.load(Ordering::Acquire)
        }))),
    );
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    state.select_source("hackernews");
    let top = "https://fixture.example/hackernews/topstories.json";
    getter
        .overrides
        .lock()
        .unwrap()
        .insert(top.to_owned(), CrawlerHttpResponse::ok(top, b"[303,304]"));
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    let calls = getter.calls();
    assert_eq!(
        calls[calls.len() - 2].url,
        "https://fixture.example/hackernews/303.json"
    );
    assert_eq!(
        calls[calls.len() - 1].url,
        "https://fixture.example/hackernews/304.json"
    );
    let previous = state.feed_items.clone();
    getter
        .overrides
        .lock()
        .unwrap()
        .insert(top.to_owned(), CrawlerHttpResponse::ok(top, b"[999]"));
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
    assert_eq!(state.feed_items, previous);
    assert_eq!(getter.calls().last().unwrap().url, top);
    stop_and_reap(&mut state);
}

#[test]
fn discover_empty_hackernews_keeps_catalog_and_retries_discovery_for_selected_source() {
    use crate::crawler_batch::{CrawlerRefreshScope, DiscoveryMode};
    use std::sync::atomic::{AtomicU64, Ordering};

    let getter = RecordingGet::new(BTreeMap::new());
    let now = Arc::new(AtomicU64::new(SYNTHETIC_NOW_MILLIS));
    let clock = Arc::clone(&now);
    let mut state = State::default();
    state.install_crawler_fixture_mode(
        mock_source_requests_with_getter(getter.clone()).unwrap(),
        OBSERVED_AT_MILLIS,
        false,
        DiscoveryMode::MixedHackerNews,
        Some(Arc::new(CrawlerRefreshScope::new(move || {
            clock.load(Ordering::Acquire)
        }))),
    );
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let catalog = state.source_options.clone();
    assert_eq!(catalog.len(), 5);
    assert!(state.crawler_discovery_note().is_some());
    state.select_source("rust-blog");
    assert!(state.crawler_discovery_note().is_none());
    state.select_source("hackernews");
    assert_eq!(
        state.crawler_discovery_note().as_deref(),
        Some("HN: first 1 of 2")
    );
    let top = "https://fixture.example/hackernews/topstories.json";
    getter
        .overrides
        .lock()
        .unwrap()
        .insert(top.to_owned(), CrawlerHttpResponse::ok(top, b"[]"));
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.selected_source, "hackernews");
    assert_eq!(state.source_options, catalog);
    assert!(
        state
            .feed_items
            .iter()
            .all(|item| !item.source_ids.contains("hackernews"))
    );
    assert_eq!(getter.calls().last().unwrap().url, top);
    assert!(state.crawler_discovery_note().is_none());

    getter.overrides.lock().unwrap().remove(top);
    now.fetch_add(120_000, Ordering::AcqRel);
    assert!(state.refresh_crawler_fixture(false));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.selected_source, "hackernews");
    assert_eq!(state.source_options, catalog);
    assert!(
        state
            .feed_items
            .iter()
            .any(|item| item.source_ids.contains("hackernews"))
    );
    assert_eq!(
        getter.calls().last().unwrap().url,
        "https://fixture.example/hackernews/302.json"
    );
    stop_and_reap(&mut state);
}

#[test]
fn discover_preview_requests_topstories_before_hackernews_items() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    state.discover_fixture();
    state.load_discover_mock_with(|| mock_source_requests_with_getter(getter.clone()));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(
        getter.calls()[0].url,
        "https://fixture.example/hackernews/topstories.json"
    );
    stop_and_reap(&mut state);
}

#[test]
fn discover_preview_restores_the_previous_crawler_and_its_selection() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, getter.clone());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let original = state.feed_items.clone();
    state.select_source("rust-blog");
    state.discover_fixture();
    state.load_discover_mock();
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    state.select_source("github-release");
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, original);
    assert_eq!(state.selected_source, "rust-blog");
    assert!(state.crawler_fixture.is_some());
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(state.feed_items, original);
    assert_eq!(state.selected_source, "rust-blog");
    assert!(!state.has_remote_work());
    stop_and_reap(&mut state);
}

#[test]
fn discover_preview_failed_refresh_keeps_accepted_mock_articles() {
    let getter = RecordingGet::new(BTreeMap::new());
    let mut state = State::default();
    state.discover_fixture();
    state.load_discover_mock();
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    // Install the same synthetic endpoint definitions with an observable getter.
    state.install_crawler_fixture(
        synthetic_endpoint_requests(getter.clone()).unwrap(),
        OBSERVED_AT_MILLIS,
        false,
    );
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let original = state.feed_items.clone();
    let url = SYNTHETIC_ENDPOINTS[2].url;
    getter.overrides.lock().unwrap().insert(
        url.to_owned(),
        CrawlerHttpResponse::status(503, url, b"unavailable"),
    );
    assert!(state.refresh_crawler_fixture(true));
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    assert_eq!(state.feed_items, original);
    assert!(!state.has_remote_work());
    state.set_workspace(Workspace::Feed);
    stop_and_reap(&mut state);
}
