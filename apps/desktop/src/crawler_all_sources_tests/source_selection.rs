use super::*;

fn click(runtime: &mut rune::Runtime<State>, key: &str) {
    runtime.frame(0.0);
    runtime.click(key);
    runtime.frame(0.0);
}

#[test]
fn returning_to_source_rejects_old_crawler_result_and_preserves_cache() {
    let getter = RecordingGet::new(BTreeMap::new());
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let blocking = Arc::new(BlockingGet {
        inner: getter.clone(),
        entered: entered_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = State::default();
    all_sources_scene_with_getter(&mut state, blocking);
    entered_rx.recv_timeout(WAIT).unwrap();
    release_tx.send(()).unwrap();
    assert!(state.wait_and_poll_crawler_worker(WAIT).unwrap());
    let previous_items = state.feed_items.clone();
    let previous_sources = state.source_options.clone();
    let url = SYNTHETIC_ENDPOINTS[0].url;
    getter.overrides.lock().unwrap().insert(
        url.to_owned(),
        CrawlerHttpResponse::ok(
            url,
            br#"{"id":301,"type":"story","title":"Obsolete response","url":"https://example.test/articles/hackernews-bounded","time":1797735000}"#,
        ),
    );
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    click(&mut runtime, "source-hackernews");
    click(&mut runtime, "refresh");
    entered_rx.recv_timeout(WAIT).unwrap();
    click(&mut runtime, "source-hackernews");
    assert_eq!(runtime.state.status, FeedStatus::CrawlerLoading);
    click(&mut runtime, "source-rust-blog");
    click(&mut runtime, "source-hackernews");
    release_tx.send(()).unwrap();
    assert!(!runtime.state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(runtime.state.feed_items, previous_items);
    assert_eq!(runtime.state.source_options, previous_sources);
    assert_eq!(runtime.state.status, FeedStatus::Refreshed);

    // Refreshing another source projects the retained cache again.
    click(&mut runtime, "source-rust-blog");
    click(&mut runtime, "refresh");
    assert!(runtime.state.wait_and_poll_crawler_worker(WAIT).unwrap());
    assert_eq!(runtime.state.feed_items, previous_items);
    stop_and_reap(&mut runtime.state);
}
