use super::*;

fn refresh(state: &mut State, now: &AtomicU64) {
    advance(now);
    assert!(state.refresh_crawler_fixture(true));
    wait(state);
}

fn not_modified(getter: &TestGet, url: &str) {
    getter.respond(url, CrawlerHttpResponse::status(304, url, b""));
}

fn assert_validator(getter: &TestGet, call_index: usize, url: &str) {
    let calls = getter.calls();
    let (actual_url, _, validators) = &calls[call_index];
    assert_eq!(actual_url, url);
    assert_eq!(validators.etag, Some(format!("\"{url}\"")));
    assert_eq!(validators.last_modified, Some(format!("modified {url}")));
}

#[test]
fn conditional_discovery_and_items_retain_their_own_snapshots() {
    let getter = TestGet::new(b"[301,302,301]");
    let mut state = State::default();
    let now = test_scene(&mut state, getter.clone());
    wait(&mut state);
    let previous = state.feed_items.clone();
    for url in [TOP_URL.to_owned(), item_url(301), item_url(302)] {
        not_modified(&getter, &url);
    }
    refresh(&mut state, &now);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items, previous);
    for (index, url) in [TOP_URL.to_owned(), item_url(301), item_url(302)]
        .iter()
        .enumerate()
    {
        assert_validator(&getter, index + 3, url);
    }
    stop(&mut state);
}

#[test]
fn changed_and_empty_discovery_snapshots_are_retained_on_304() {
    let getter = TestGet::new(b"[301,302]");
    let mut state = State::default();
    let now = test_scene(&mut state, getter.clone());
    wait(&mut state);
    getter.set_top(b"[302,303,302]");
    not_modified(&getter, &item_url(302));
    refresh(&mut state, &now);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(ids(&state), ["303", "302"]);
    assert_eq!(
        &getter.urls()[3..],
        [TOP_URL.to_owned(), item_url(302), item_url(303)]
    );
    assert_validator(&getter, 4, &item_url(302));
    assert_eq!(getter.calls()[5].2, ResponseValidators::default());

    getter.set_top(b"[]");
    refresh(&mut state, &now);
    assert!(state.feed_items.is_empty());
    not_modified(&getter, TOP_URL);
    refresh(&mut state, &now);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert!(state.feed_items.is_empty());
    assert_eq!(&getter.urls()[6..], [TOP_URL, TOP_URL]);
    assert_validator(&getter, 7, TOP_URL);
    stop(&mut state);
}

#[test]
fn responses_without_an_accepted_snapshot_or_matching_item_are_rejected() {
    let wrong_deleted = br#"{"id":302,"deleted":true}"#.as_slice();
    let right_deleted = br#"{"id":301,"deleted":true}"#.as_slice();
    for (url, response, expected_calls) in [
        (
            TOP_URL.to_owned(),
            CrawlerHttpResponse::status(304, TOP_URL, b""),
            1,
        ),
        (
            item_url(301),
            CrawlerHttpResponse::status(304, item_url(301), b""),
            2,
        ),
        (
            item_url(301),
            CrawlerHttpResponse::ok(item_url(301), wrong_deleted),
            2,
        ),
        (
            item_url(301),
            CrawlerHttpResponse::ok(item_url(301), right_deleted),
            2,
        ),
        (
            item_url(301),
            CrawlerHttpResponse::ok(item_url(301), b"null"),
            2,
        ),
    ] {
        let getter = TestGet::new(b"[301]");
        getter.respond(&url, response);
        let mut state = State::default();
        test_scene(&mut state, getter.clone());
        wait(&mut state);
        assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
        assert!(state.feed_items.is_empty());
        assert_eq!(getter.urls().len(), expected_calls);
        stop(&mut state);
    }
}

#[test]
fn failed_batch_does_not_accept_new_ids_or_validators() {
    let getter = TestGet::new(b"[301,302]");
    let mut state = State::default();
    let now = test_scene(&mut state, getter.clone());
    wait(&mut state);
    let previous = state.feed_items.clone();
    getter.set_top(b"[303,302]");
    getter.respond(
        &item_url(302),
        CrawlerHttpResponse::status(503, item_url(302), b""),
    );
    refresh(&mut state, &now);
    assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
    assert_eq!(state.feed_items, previous);
    getter.clear_responses();
    for url in [TOP_URL.to_owned(), item_url(301), item_url(302)] {
        not_modified(&getter, &url);
    }
    refresh(&mut state, &now);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items, previous);
    assert_eq!(
        &getter.urls()[6..],
        [TOP_URL.to_owned(), item_url(301), item_url(302)]
    );
    assert_validator(&getter, 6, TOP_URL);
    assert_validator(&getter, 7, &item_url(301));
    assert_validator(&getter, 8, &item_url(302));
    stop(&mut state);
}

#[test]
fn queued_result_cancelled_before_projection_does_not_accept_snapshots() {
    let getter = TestGet::new(b"[301,302]");
    let mut state = State::default();
    let now = test_scene(&mut state, getter.clone());
    wait(&mut state);
    let previous = state.feed_items.clone();
    getter.set_top(b"[303]");
    advance(&now);
    assert!(state.refresh_crawler_fixture(true));
    let event = state
        .crawler_worker
        .as_ref()
        .unwrap()
        .wait_event(WAIT)
        .unwrap();
    state.cancel_crawler_refresh();
    drop(event);
    assert_eq!(state.feed_items, previous);
    for url in [TOP_URL.to_owned(), item_url(301), item_url(302)] {
        not_modified(&getter, &url);
    }
    refresh(&mut state, &now);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.feed_items, previous);
    assert_eq!(
        &getter.urls()[5..],
        [TOP_URL.to_owned(), item_url(301), item_url(302)]
    );
    assert_validator(&getter, 5, TOP_URL);
    stop(&mut state);
}

#[test]
fn discovery_reserves_only_started_requests_when_a_selected_item_is_not_due() {
    let getter = TestGet::new(b"[301,302]");
    let mut endpoints = requests(getter.clone()).expect("synthetic endpoints register");
    let request_ids = (1..=endpoints.len() as u64).collect::<Vec<_>>();
    let cancelled = AtomicBool::new(false);
    let mut accepted_ids = None;
    assert!(
        execute_discovery(
            &mut endpoints,
            &request_ids,
            &cancelled,
            OBSERVED_AT,
            &mut accepted_ids,
        )
        .is_ok()
    );
    let previous_ids = accepted_ids.clone();
    let item = endpoints
        .iter_mut()
        .find(|item| item.endpoint_id == "item-302")
        .unwrap();
    item.runtime
        .run_once(SOURCE, "item-302", NOW + 120_000, None, None)
        .expect("independent item request");
    for endpoint in &mut endpoints {
        endpoint.now_millis = NOW + 150_000;
    }
    getter.set_top(b"[303,302]");
    let before = getter.urls().len();
    assert!(matches!(
        execute_discovery(
            &mut endpoints,
            &request_ids,
            &cancelled,
            OBSERVED_AT,
            &mut accepted_ids
        ),
        Err(CrawlerBatchError::NotDue { retry_at_millis, now_millis })
            if retry_at_millis == NOW + 270_000 && now_millis == NOW + 150_000
    ));
    assert_eq!(&getter.urls()[before..], [TOP_URL]);
    assert_eq!(accepted_ids, previous_ids);
    assert_eq!(
        endpoints[0]
            .runtime
            .next_allowed_at_millis(SOURCE, "topstories"),
        Some(NOW + 270_000)
    );
    let unselected = endpoints
        .iter()
        .find(|item| item.endpoint_id == "item-303")
        .unwrap();
    assert_eq!(
        unselected
            .runtime
            .next_allowed_at_millis(SOURCE, "item-303"),
        None
    );
}

#[test]
fn discovery_reports_the_latest_selected_item_retry_without_starting_items() {
    let getter = TestGet::new(b"[301,302]");
    let mut endpoints = requests(getter.clone()).expect("synthetic endpoints register");
    let request_ids = (1..=endpoints.len() as u64).collect::<Vec<_>>();
    let cancelled = AtomicBool::new(false);
    let mut accepted_ids = None;
    assert!(
        execute_discovery(
            &mut endpoints,
            &request_ids,
            &cancelled,
            OBSERVED_AT,
            &mut accepted_ids
        )
        .is_ok()
    );
    let mut limited = CrawlerHttpResponse::status(429, item_url(302), b"");
    limited.headers.retry_after = Some("600".into());
    getter.respond(&item_url(302), limited);
    for (id, at) in [(302, NOW + 120_000), (301, NOW + 140_000)] {
        endpoints
            .iter_mut()
            .find(|item| item.endpoint_id == format!("item-{id}"))
            .unwrap()
            .runtime
            .run_once(SOURCE, &format!("item-{id}"), at, None, None)
            .expect("independent item request");
    }
    let rate_limited_until = endpoints
        .iter()
        .find(|item| item.endpoint_id == "item-302")
        .unwrap()
        .runtime
        .next_allowed_at_millis(SOURCE, "item-302")
        .unwrap();
    assert!(rate_limited_until >= NOW + 720_000);
    for endpoint in &mut endpoints {
        endpoint.now_millis = NOW + 150_000;
    }
    let before = getter.urls().len();
    match execute_discovery(
        &mut endpoints,
        &request_ids,
        &cancelled,
        OBSERVED_AT,
        &mut accepted_ids,
    ) {
        Err(CrawlerBatchError::NotDue {
            retry_at_millis,
            now_millis,
        }) => {
            assert_eq!(retry_at_millis, rate_limited_until);
            assert_eq!(now_millis, NOW + 150_000);
        }
        _ => panic!("discovery must defer the selected items"),
    }
    assert_eq!(&getter.urls()[before..], [TOP_URL]);
}

#[test]
fn reinstall_does_not_reuse_discovery_or_item_snapshots() {
    let getter = TestGet::new(b"[301]");
    let mut state = State::default();
    test_scene(&mut state, getter.clone());
    wait(&mut state);
    not_modified(&getter, TOP_URL);
    test_scene(&mut state, getter.clone());
    wait(&mut state);
    assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
    assert_eq!(getter.calls()[2].2, ResponseValidators::default());
    assert_eq!(&getter.urls()[2..], [TOP_URL]);
    getter.clear_responses();
    not_modified(&getter, &item_url(301));
    test_scene(&mut state, getter.clone());
    wait(&mut state);
    assert!(matches!(state.status, FeedStatus::CrawlerError(_)));
    assert_eq!(getter.calls()[4].2, ResponseValidators::default());
    stop(&mut state);
}
