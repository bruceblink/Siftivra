use super::*;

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
