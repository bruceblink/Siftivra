use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Mutex, mpsc};
use std::thread::{self, JoinHandle};

use rune::{Key, KeyEvent, TextEdit, Tx};
use siftivra_contract::SourceResponse;
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

use crate::crawler_catalog::{reviewed_sources, status_label};
use crate::design_system::Appearance;
use crate::feed::{
    ALL_SOURCES, FIXTURE_REMOTE_BATCH_JSON, FIXTURE_SOURCES_JSON, FeedStatus, SourceOption,
    apply_fixture_result, load_fixture_items, load_remote_sources, safe_external_url,
    source_items_to_feed, validate_remote_base_url,
};
use crate::load_remote_items;
use crate::state::{State, discover_remote_sources_with_base_url};
use crate::ui::{filtered_items, next_selected_item, on_key};

static BATCH_FIXTURE_LOCK: Mutex<()> = Mutex::new(());

fn read_http_request(stream: &mut TcpStream) -> Vec<u8> {
    let mut request = Vec::new();
    let mut chunk = [0_u8; 4 * 1024];
    loop {
        let count = stream.read(&mut chunk).expect("read HTTP request");
        if count == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..count]);
        let Some(headers_end) = request.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let headers = String::from_utf8_lossy(&request[..headers_end]);
        let content_length = headers.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        });
        let Some(content_length) = content_length else {
            break;
        };
        if request.len() >= headers_end + 4 + content_length {
            break;
        }
    }
    request
}

fn remote_batch_body_for_source(source_id: &str) -> Vec<u8> {
    let mut body: serde_json::Value =
        serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).expect("remote batch fixture JSON");
    body["data"][0]["id"] = serde_json::Value::String(source_id.to_owned());
    body["meta"]["filters"]["sourceIds"] = serde_json::json!([source_id]);
    serde_json::to_vec(&body).expect("remote batch fixture serialization")
}

fn start_batch_fixture(source_id: &str) -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local batch fixture");
    let address = listener.local_addr().expect("batch fixture address");
    let response_body = remote_batch_body_for_source(source_id);
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept batch request");
        let request = read_http_request(&mut stream);

        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            response_body.len()
        );
        stream
            .write_all(response_headers.as_bytes())
            .expect("write batch response headers");
        stream
            .write_all(&response_body)
            .expect("write batch response body");
        request
    });
    (format!("http://{address}"), worker)
}

fn start_sources_fixture() -> (String, JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local sources fixture");
    let address = listener.local_addr().expect("sources fixture address");
    let worker = thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("accept sources request");
        let request = read_http_request(&mut stream);

        let response_headers = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            FIXTURE_SOURCES_JSON.len()
        );
        stream
            .write_all(response_headers.as_bytes())
            .expect("write sources response headers");
        stream
            .write_all(FIXTURE_SOURCES_JSON)
            .expect("write sources response body");
        request
    });
    (format!("http://{address}"), worker)
}

#[test]
fn fixture_refresh_changes_state() {
    let mut state = State::default();
    assert!(!state.refreshed);
    state.refresh_fixture();
    assert!(state.refreshed);
}

#[test]
fn discover_fixture_loads_all_crawler_sources_without_network_state() {
    let mut state = State::default();

    state.discover_fixture();

    assert_eq!(state.workspace, crate::state::Workspace::Discover);
    assert_eq!(state.feed_items.len(), 6);
    assert_eq!(state.source_options.len(), 5);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert!(state.refreshed);
    assert!(state.remote_result.is_none());
    assert!(state.remote_control.is_none());
}

#[test]
fn leaving_discover_restores_the_default_feed_fixture() {
    let mut state = State::default();

    state.discover_fixture();
    assert_eq!(state.feed_items.len(), 6);

    state.set_workspace(crate::state::Workspace::Feed);

    assert_eq!(state.feed_items.len(), 4);
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(state.selected_source, ALL_SOURCES);
}

#[test]
fn appearance_toggle_preserves_feed_and_remote_state() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("fixture-rust-offline".to_owned());
    state.selected_source = "hackernews".to_owned();
    let remote_base_url = state.remote_base_url.text.clone();

    assert_eq!(state.appearance, Appearance::Dark);
    state.toggle_appearance();
    assert_eq!(state.appearance, Appearance::Light);
    assert_eq!(state.selected_item.as_deref(), Some("fixture-rust-offline"));
    assert_eq!(state.selected_source, "hackernews");
    assert_eq!(state.remote_base_url.text, remote_base_url);

    state.toggle_appearance();
    assert_eq!(state.appearance, Appearance::Dark);
}

#[test]
fn gallery_enter_records_only_gallery_activation() {
    let mut state = State::default();
    state.record_gallery_activation("gallery-button-default");
    assert_eq!(state.gallery_action_count, 1);
    assert_eq!(state.gallery_last_action, "gallery-button-default");
    assert!(state.feed_items.is_empty());
}

#[test]
fn default_state_keeps_crawler_sources_reviewed_without_starting_network_work() {
    let state = State::default();
    assert_eq!(state.crawler_catalog, reviewed_sources());
    assert!(status_label(state.crawler_catalog).contains("approval required"));
    assert!(state.remote_result.is_none());
    assert!(state.remote_control.is_none());
}

#[test]
fn remote_loader_posts_batch_and_maps_feed_items() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("batch fixture lock");
    let (base_url, worker) = start_batch_fixture("hackernews");

    let items = load_remote_items(&base_url).expect("local remote fixture should load");
    let request = String::from_utf8(worker.join().expect("batch fixture worker"))
        .expect("batch request is valid UTF-8");

    assert!(
        request.starts_with("POST /api/v1/sources/batch HTTP/1.1"),
        "unexpected request: {request}"
    );
    assert!(
        request.contains("hackernews"),
        "unexpected request body: {request}"
    );
    assert!(
        request.contains("limit"),
        "unexpected request body: {request}"
    );
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].id, "fixture-rust-offline");
    assert_eq!(items[0].title, "How Rust makes offline apps reliable");
    assert!(items[0].source_ids.contains("hackernews"));
}

#[test]
fn undated_source_items_use_updated_time_and_sort_stably() {
    let make_source = |items: serde_json::Value| {
        serde_json::from_value::<SourceResponse>(serde_json::json!({
            "id": "hackernews",
            "status": "success",
            "updatedTime": "2026-12-20T03:00:00Z",
            "items": items,
        }))
        .expect("undated source fixture should decode")
    };
    let make_snapshot = |source: SourceResponse| {
        let mut reducer = Reducer::default();
        let items = source_items_to_feed(source);
        assert_eq!(
            reducer.apply(Scope::new("undated-source"), SourceResult::complete(items)),
            ApplyOutcome::Applied
        );
        reducer
            .snapshot(Scope::new("undated-source"))
            .expect("undated source snapshot")
            .items()
            .to_vec()
    };
    let undated = serde_json::json!({
        "id": "undated",
        "title": "Undated article",
        "url": "https://example.test/articles/undated"
    });
    let dated = serde_json::json!({
        "id": "dated",
        "title": "Dated article",
        "url": "https://example.test/articles/dated",
        "pubDate": "2026-12-20T02:45:00Z"
    });
    let first = make_snapshot(make_source(serde_json::json!([
        dated.clone(),
        undated.clone()
    ])));
    let second = make_snapshot(make_source(serde_json::json!([undated, dated])));

    assert_eq!(first, second);
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].id, "undated");
    assert_eq!(first[0].published_at, "2026-12-20T03:00:00Z");
}

#[test]
fn source_item_extra_date_precedes_updated_time_fallback() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "hackernews",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "extra-date",
            "title": "Extra date article",
            "url": "https://example.test/articles/extra-date",
            "extra": {"date": "2026-12-20T02:50:00Z"}
        }]
    }))
    .expect("extra date source fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].published_at, "2026-12-20T02:50:00Z");
}

#[test]
fn invalid_extra_date_uses_updated_time_fallback() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "hackernews",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "invalid-extra-date",
            "title": "Invalid extra date article",
            "url": "https://example.test/articles/invalid-extra-date",
            "extra": {"date": {"not": "a date"}}
        }]
    }))
    .expect("invalid extra date fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items.len(), 1);
    assert_eq!(items[0].published_at, "2026-12-20T03:00:00Z");
}

#[test]
fn numeric_pub_dates_are_formatted_as_utc_rfc3339() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "hackernews",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "seconds",
            "title": "Seconds timestamp",
            "url": "https://example.test/articles/seconds",
            "pubDate": 1797734700
        }, {
            "id": "milliseconds",
            "title": "Milliseconds timestamp",
            "url": "https://example.test/articles/milliseconds",
            "pubDate": 1797734700123_u64
        }, {
            "id": "numeric-string",
            "title": "Numeric string timestamp",
            "url": "https://example.test/articles/numeric-string",
            "pubDate": "1797733800"
        }]
    }))
    .expect("numeric date source fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items[0].published_at, "2026-12-20T02:45:00Z");
    assert_eq!(items[1].published_at, "2026-12-20T02:45:00.123Z");
    assert_eq!(items[2].published_at, "2026-12-20T02:30:00Z");
}

#[test]
fn string_dates_stay_unchanged_and_invalid_numbers_use_updated_time() {
    let source = serde_json::from_value::<SourceResponse>(serde_json::json!({
        "id": "mixed-source",
        "status": "success",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "string-date",
            "title": "String date",
            "url": "https://example.test/articles/string-date",
            "pubDate": "2026-12-20T02:45:00+01:00"
        }, {
            "id": "invalid-number",
            "title": "Invalid number",
            "url": "https://example.test/articles/invalid-number",
            "pubDate": -1
        }]
    }))
    .expect("mixed date source fixture should decode");

    let items = source_items_to_feed(source);

    assert_eq!(items[0].published_at, "2026-12-20T02:45:00+01:00");
    assert_eq!(items[1].published_at, "2026-12-20T03:00:00Z");
}

#[test]
fn remote_loader_rejects_invalid_base_url_before_network_io() {
    let error = load_remote_items("file:///tmp/news").expect_err("file URL must be rejected");

    assert!(
        error.contains("source base URL"),
        "unexpected error: {error}"
    );
}

#[test]
fn remote_source_discovery_gets_validated_enabled_sources() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("sources fixture lock");
    let (base_url, worker) = start_sources_fixture();

    let sources = load_remote_sources(&base_url).expect("local sources fixture should decode");
    let request = String::from_utf8(worker.join().expect("sources fixture worker"))
        .expect("sources request is valid UTF-8");

    assert!(
        request.starts_with("GET /api/v1/sources HTTP/1.1"),
        "unexpected request: {request}"
    );
    assert_eq!(
        sources,
        vec![SourceOption {
            id: "hackernews".into(),
            name: "Hacker News".into(),
        }]
    );
}

#[test]
fn remote_base_url_validation_requires_explicit_http_url() {
    assert_eq!(
        validate_remote_base_url("https://news.example.test/"),
        Ok("https://news.example.test".to_owned())
    );
    for invalid in [
        "",
        " https://news.example.test",
        "file:///tmp/news",
        "https://news.example.test?token=secret",
        "https://news.example.test#fragment",
    ] {
        assert!(
            validate_remote_base_url(invalid).is_err(),
            "unexpectedly accepted {invalid:?}"
        );
    }
}

#[test]
fn remote_refresh_runs_off_ui_thread_and_replaces_feed_after_poll() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    state.begin_remote_refresh_with(|_| load_fixture_items());
    assert_eq!(state.status, FeedStatus::RemoteLoading);

    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(changed, "remote worker did not publish a result");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items.len(), 4);
    assert!(
        state
            .source_options
            .iter()
            .any(|source| source.id == "hackernews")
    );
}

#[test]
fn late_remote_result_cannot_replace_newer_feed() {
    let (old_started_tx, old_started_rx) = mpsc::channel();
    let (old_release_tx, old_release_rx) = mpsc::channel();
    let (old_done_tx, old_done_rx) = mpsc::channel();
    let (new_done_tx, new_done_rx) = mpsc::channel();
    let old_item = sample_item("old-remote");
    let new_item = sample_item("new-remote");
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    let old_item_for_loader = old_item.clone();
    state.begin_remote_refresh_with(move |_| {
        old_started_tx.send(()).expect("old loader start receiver");
        old_release_rx.recv().expect("old loader release signal");
        old_done_tx
            .send(())
            .expect("old loader completion receiver");
        Ok(vec![old_item_for_loader])
    });
    old_started_rx.recv().expect("old loader started");

    let new_item_for_loader = new_item.clone();
    state.begin_remote_refresh_with(move |_| {
        new_done_tx
            .send(())
            .expect("new loader completion receiver");
        Ok(vec![new_item_for_loader])
    });
    new_done_rx.recv().expect("new loader completed");

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::yield_now();
    }

    old_release_tx.send(()).expect("release old loader");
    old_done_rx.recv().expect("old loader completed");
    for _ in 0..100 {
        state.poll_remote();
        thread::yield_now();
    }

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items, vec![new_item]);
    assert_ne!(state.feed_items, vec![old_item]);
}

#[test]
fn selected_remote_source_is_used_for_batch_request() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("batch fixture lock");
    let (base_url, worker) = start_batch_fixture("rust-blog");
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        selected_source: "rust-blog".into(),
        ..State::default()
    };

    state.begin_remote_refresh();
    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        changed,
        "remote worker did not publish selected source result"
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    let request = String::from_utf8(worker.join().expect("batch fixture worker"))
        .expect("batch request is valid UTF-8");
    assert!(
        request.contains(r#""sources":["rust-blog"]"#),
        "unexpected request: {request}"
    );
}

#[test]
fn source_discovery_worker_updates_sources_without_replacing_feed() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous_items = state.feed_items.clone();
    state.begin_source_discovery_with(|_| {
        Ok(vec![SourceOption {
            id: "remote-source".into(),
            name: "Remote source".into(),
        }])
    });

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    assert_eq!(state.feed_items, previous_items);
    assert_eq!(state.selected_source, "remote-source");
    assert_eq!(state.source_options.len(), 1);
}

#[test]
fn remote_refresh_preserves_discovered_source_names() {
    let mut state = State {
        source_options: vec![SourceOption {
            id: "hackernews".into(),
            name: "Discovered Hacker News".into(),
        }],
        ..State::default()
    };
    state.begin_remote_refresh_with(|_| load_fixture_items());

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.selected_source, ALL_SOURCES);
    assert_eq!(
        state
            .source_options
            .iter()
            .find(|source| source.id == "hackernews")
            .map(|source| source.name.as_str()),
        Some("Discovered Hacker News")
    );
}

#[test]
fn remote_refresh_preserves_selected_source_when_result_contains_it() {
    let mut state = State {
        selected_source: "hackernews".into(),
        ..State::default()
    };
    state.begin_remote_refresh_with(|_| load_fixture_items());

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.selected_source, "hackernews");
}

#[test]
fn remote_refresh_falls_back_to_all_sources_when_selection_disappears() {
    let mut state = State {
        selected_source: "missing-source".into(),
        ..State::default()
    };
    state.begin_remote_refresh_with(|_| load_fixture_items());

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.selected_source, ALL_SOURCES);
}

#[test]
fn source_discovery_failure_keeps_existing_sources_and_feed() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous_items = state.feed_items.clone();
    let previous_sources = state.source_options.clone();
    state.begin_source_discovery_with(|_| Err("sources unavailable".into()));

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        state.status,
        FeedStatus::RemoteSourcesError("sources unavailable".into())
    );
    assert_eq!(state.feed_items, previous_items);
    assert_eq!(state.source_options, previous_sources);
}

#[test]
fn default_state_has_no_remote_work_pending() {
    let state = State::default();

    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
}

#[test]
fn feed_scroll_records_a_clamped_virtual_anchor() {
    let mut state = State::default();

    state.record_feed_scroll(100, 99_999.0, 100.0, "all|");

    assert_eq!(state.feed_scroll_offset, 8_700.0);
    let anchor = state.feed_scroll_anchor.expect("non-empty feed has anchor");
    assert_eq!(anchor.row.index(), 98);
    assert_eq!(anchor.intra_row_offset, 76.0);
}

#[test]
fn feed_scroll_scope_change_resets_old_anchor_and_empty_rows() {
    let mut state = State::default();
    state.record_feed_scroll(100, 1_000.0, 100.0, "all|");
    assert!(state.feed_scroll_anchor.is_some());

    state.record_feed_scroll(0, 1_000.0, f64::NAN, "rust-blog|GUI");

    assert_eq!(state.feed_scroll_offset, 0.0);
    assert!(state.feed_scroll_anchor.is_none());
    assert_eq!(state.feed_scroll_scope, "rust-blog|GUI");
}

fn virtual_feed_items(count: usize) -> Vec<FeedItem> {
    (0..count)
        .map(|index| {
            FeedItem::new(
                format!("item-{index}"),
                format!("Synthetic article {index}"),
                format!("https://example.test/articles/{index}"),
                "2026-12-23T00:00:00Z",
                if index % 2 == 0 {
                    "rust-blog"
                } else {
                    "hackernews"
                },
            )
        })
        .collect()
}

#[test]
fn filtered_scroll_keeps_a_surviving_article_anchor_after_index_shift() {
    let items = virtual_feed_items(10_000);
    let mut state = State::default();
    let offset = 25.0 * crate::state::FEED_ROW_HEIGHT + 17.0;

    state.record_feed_scroll_for_items(&items, offset, 200.0, "Feed|all|");
    assert_eq!(
        state.feed_scroll_anchor_id.as_deref(),
        Some("item-25"),
        "the first capture must bind the numeric anchor to an article ID"
    );

    let filtered = items.iter().skip(10).cloned().collect::<Vec<_>>();
    state.record_feed_scroll_for_items(&filtered, 0.0, 200.0, "Feed|all|article");

    let anchor = state
        .feed_scroll_anchor
        .expect("filtered results keep a valid anchor");
    assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("item-25"));
    assert_eq!(anchor.row.index(), 15);
    assert_eq!(
        state.feed_scroll_offset,
        15.0 * crate::state::FEED_ROW_HEIGHT + 17.0
    );
}

#[test]
fn feed_refresh_uses_article_id_then_deterministic_index_fallback() {
    let initial = virtual_feed_items(10_000);
    let mut state = State {
        feed_items: initial.clone(),
        ..State::default()
    };
    let offset = 25.0 * crate::state::FEED_ROW_HEIGHT + 17.0;
    state.record_feed_scroll_for_items(&initial, offset, 200.0, "Feed|all|");

    let mut reordered = initial.clone();
    let item = reordered.remove(25);
    reordered.insert(60, item);
    state.feed_items = reordered;
    state.restore_feed_scroll_after_items_change();
    assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("item-25"));
    assert_eq!(
        state
            .feed_scroll_anchor
            .expect("reordered anchor")
            .row
            .index(),
        60
    );

    state.feed_items.retain(|item| item.id != "item-25");
    state.restore_feed_scroll_after_items_change();
    assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("item-61"));
    assert_eq!(
        state
            .feed_scroll_anchor
            .expect("fallback anchor")
            .row
            .index(),
        60
    );
}

#[test]
fn ten_thousand_filtered_rows_keep_virtual_render_range_bounded() {
    use siftivra_core::virtual_feed::VirtualFeedWindow;

    let window = VirtualFeedWindow::new(
        10_000,
        crate::state::FEED_ROW_HEIGHT,
        640.0,
        400_000.0,
        crate::state::FEED_OVERSCAN_ROWS,
    )
    .expect("large fixture must produce a finite virtual window");
    let range = window.visible_range();

    assert!(range.start < range.end);
    assert!(range.end <= 10_000);
    assert!(
        range.len() <= 13,
        "virtual rendering must not materialize all rows: {range:?}"
    );
}

#[test]
fn discover_scene_requires_explicit_base_url_and_keeps_default_state_offline() {
    let mut state = State::default();

    assert!(!discover_remote_sources_with_base_url(&mut state, None));
    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
}

#[test]
fn invalid_remote_opt_in_keeps_existing_feed_and_never_starts_worker() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous = state.feed_items.clone();
    state.remote_base_url = TextEdit::new("file:///tmp/news");

    state.begin_remote_refresh();

    assert_eq!(
        state.status,
        FeedStatus::RemoteError("remote base URL must be an absolute HTTP(S) URL".into())
    );
    assert_eq!(state.feed_items, previous);
    assert!(state.remote_result.is_none());
}

fn sample_item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Sample title",
        "https://example.test/sample",
        "2026-12-20T00:00:00Z",
        "sample-source",
    )
}

#[test]
fn successful_fixture_result_replaces_items_and_sets_refreshed_status() {
    let previous = vec![sample_item("old")];
    let current = vec![sample_item("new")];
    let (items, status) = apply_fixture_result(&previous, Ok(current.clone()));

    assert_eq!(items, current);
    assert_eq!(status, FeedStatus::Refreshed);
}

#[test]
fn invalid_fixture_result_retains_items_and_sets_error_status() {
    let previous = vec![sample_item("old")];
    let (items, status) = apply_fixture_result(&previous, Err("invalid response".into()));

    assert_eq!(items, previous);
    assert_eq!(status, FeedStatus::Error("invalid response".into()));
}

#[test]
fn selected_source_filters_fixture_items() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, "rust-blog", "");

    assert_eq!(items.len(), 4);
    assert_eq!(visible.len(), 2);
    assert!(
        visible
            .iter()
            .all(|item| item.source_ids.contains("rust-blog"))
    );
}

#[test]
fn title_filter_matches_case_insensitively() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, ALL_SOURCES, "RELIABLE");

    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].id, "1");
}

#[test]
fn source_and_title_filters_keep_empty_results_visible() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, "rust-blog", "no matching title");

    assert!(visible.is_empty());
    assert_eq!(visible.len(), 0);
}

#[test]
fn keyboard_selection_moves_through_visible_items_and_clamps() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, ALL_SOURCES, "");

    assert_eq!(
        next_selected_item(&visible, None, true).as_deref(),
        Some(visible[0].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[0].id.as_str()), true).as_deref(),
        Some(visible[1].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[0].id.as_str()), false).as_deref(),
        Some(visible[0].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[3].id.as_str()), true).as_deref(),
        Some(visible[3].id.as_str())
    );
}

#[test]
fn keyboard_handler_updates_selection_and_clears_with_escape() {
    let mut state = State::default();
    state.refresh_fixture();
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("1"));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("2"));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));
    assert!(state.selected_item.is_none());
}

#[test]
fn enter_requests_the_selected_safe_external_url() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("1".to_owned());
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Enter), &mut tx));
    let requests = tx.take_cold(|cold| &mut cold.open_urls);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url,
        "https://example.test/articles/rust-offline"
    );
}

#[test]
fn safe_external_url_accepts_http_and_https_only() {
    assert_eq!(
        safe_external_url("https://example.test/articles/rust"),
        Some("https://example.test/articles/rust")
    );
    assert_eq!(
        safe_external_url("HTTP://example.test/articles/rust"),
        Some("HTTP://example.test/articles/rust")
    );
    for invalid in [
        "javascript:alert(1)",
        "file:///tmp/article",
        "https:///missing-host",
        "https://user@example.test/article",
        "https://example.test:bad/article",
        "https://example.test:/article",
        " https://example.test/article",
        "https://example.test/article\nnext",
    ] {
        assert_eq!(
            safe_external_url(invalid),
            None,
            "unexpectedly accepted {invalid:?}"
        );
    }
}

#[test]
fn focused_text_input_does_not_route_keys_to_feed_selection_or_external_links() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("1".to_owned());
    state.filter_text = TextEdit::new("中文 e\u{301} 日本語");
    state.filter_text.focused = true;
    let mut tx = Tx::default();

    for key in [Key::Up, Key::Down, Key::Enter, Key::Escape, Key::Tab] {
        assert!(!on_key(&mut state, &KeyEvent::from(key), &mut tx));
    }

    assert_eq!(state.selected_item.as_deref(), Some("1"));
    assert!(tx.take_cold(|cold| &mut cold.open_urls).is_empty());
    assert_eq!(state.filter_text.text, "中文 e\u{301} 日本語");
}

#[test]
fn text_input_unicode_selection_is_preserved_at_character_boundaries() {
    let mut edit = TextEdit::new("中文 e\u{301} 日本語");
    let text_len = edit.text.len();

    edit.set_selection(0, text_len);
    assert_eq!(edit.selected(), "中文 e\u{301} 日本語");

    edit.set_caret(text_len);
    edit.insert(" ✅");
    assert_eq!(edit.text, "中文 e\u{301} 日本語 ✅");
    assert!(edit.text.is_char_boundary(edit.anchor));
    assert!(edit.text.is_char_boundary(edit.focus));
}

#[test]
fn blurring_text_input_restores_global_keyboard_navigation() {
    let mut state = State::default();
    state.refresh_fixture();
    state.filter_text.focused = true;
    let mut tx = Tx::default();

    assert!(!on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert!(state.selected_item.is_none());

    state.filter_text.focused = false;
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("1"));
}

#[test]
fn refresh_preserves_source_and_title_filter_state() {
    let mut state = State {
        selected_source: "rust-blog".to_owned(),
        filter_text: TextEdit::new("GUI"),
        ..State::default()
    };

    state.refresh_fixture();

    assert_eq!(state.selected_source, "rust-blog");
    assert_eq!(state.filter_text.text, "GUI");
    assert_eq!(
        filtered_items(
            &state.feed_items,
            &state.selected_source,
            &state.filter_text.text,
        )
        .len(),
        1
    );
}
