use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use rune::TextEdit;
use serde_json::{Value, json};
use siftivra_core::feed::FeedItem;

use super::poll_until_changed;
use crate::feed::{
    ALL_SOURCES, FIXTURE_BATCH_JSON, FIXTURE_REMOTE_BATCH_JSON, FIXTURE_SOURCES_JSON, FeedStatus,
};
use crate::state::State;

pub(super) fn catalog() -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(FIXTURE_SOURCES_JSON).unwrap();
    let first_source = &mut body["data"]["sources"][0];
    first_source["name"] = json!("Discovered Hacker News");
    first_source["title"] = json!("Discovered Hacker News");
    let source = &mut body["data"]["sources"][1];
    source["id"] = json!("rust-blog");
    source["name"] = json!("Rust Blog");
    source["title"] = json!("Rust Blog");
    source["disabled"] = json!(false);
    source["disableReason"] = Value::Null;
    body["meta"]["disabledCount"] = json!(0);
    serde_json::to_vec(&body).unwrap()
}

pub(super) fn updated_catalog() -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(&catalog()).unwrap();
    body["data"]["sources"][0]["name"] = json!("Updated Hacker News");
    body["data"]["sources"][0]["title"] = json!("Updated Hacker News");
    body["data"]["sources"][1]["id"] = json!("github-release");
    body["data"]["sources"][1]["name"] = json!("GitHub Releases");
    body["data"]["sources"][1]["title"] = json!("GitHub Releases");
    serde_json::to_vec(&body).unwrap()
}

pub(super) fn empty_catalog() -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(&catalog()).unwrap();
    for source in body["data"]["sources"].as_array_mut().unwrap() {
        source["disabled"] = json!(true);
        source["disableReason"] = json!("maintenance");
    }
    body["meta"]["disabledCount"] = json!(2);
    serde_json::to_vec(&body).unwrap()
}

fn enabled_source_ids(count: usize) -> Vec<String> {
    (0..count)
        .map(|index| format!("source-{index:03}"))
        .collect()
}

fn catalog_with_enabled_sources(source_ids: &[String]) -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(FIXTURE_SOURCES_JSON).unwrap();
    let template = body["data"]["sources"][0].clone();
    body["data"]["sources"] = json!(
        source_ids
            .iter()
            .map(|source_id| {
                let mut source = template.clone();
                source["id"] = json!(source_id);
                source["name"] = json!(source_id);
                source["title"] = json!(source_id);
                source["disabled"] = json!(false);
                source["disableReason"] = Value::Null;
                source
            })
            .collect::<Vec<_>>()
    );
    body["meta"]["sourceCount"] = json!(source_ids.len());
    body["meta"]["disabledCount"] = json!(0);
    serde_json::to_vec(&body).unwrap()
}

pub(super) fn empty_batch_for_sources(source_ids: &[String]) -> Vec<u8> {
    let data = source_ids
        .iter()
        .map(|source_id| {
            json!({
                "id": source_id,
                "status": "empty",
                "name": source_id,
                "updatedTime": 1797735600000_u64,
                "items": [],
            })
        })
        .collect::<Vec<_>>();
    serde_json::to_vec(&json!({
        "data": data,
        "meta": {
            "generatedAt": 1797735600000_u64,
            "requestedSourceCount": source_ids.len(),
            "resolvedSourceCount": source_ids.len(),
            "partial": false,
            "omittedSourceIds": [],
            "itemCount": 0,
            "unfilteredItemCount": 0,
            "filters": {
                "sourceIds": source_ids,
                "columns": [],
                "types": [],
                "limit": 20,
            },
        },
        "errors": [],
    }))
    .unwrap()
}

pub(super) fn batch(source: &str, empty: bool) -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).unwrap();
    body["data"][0]["id"] = json!(source);
    body["meta"]["filters"]["sourceIds"] = json!([source]);
    if empty {
        body["data"][0]["status"] = json!("empty");
        body["data"][0]["items"] = json!([]);
        body["meta"]["itemCount"] = json!(0);
        body["meta"]["unfilteredItemCount"] = json!(0);
    }
    serde_json::to_vec(&body).unwrap()
}

fn partial_batch_with_omitted_source(omitted: &str) -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).unwrap();
    body["meta"]["requestedSourceCount"] = json!(2);
    body["meta"]["partial"] = json!(true);
    body["meta"]["omittedSourceIds"] = json!([omitted]);
    body["meta"]["filters"]["sourceIds"] = json!(["hackernews", omitted]);
    body["errors"] = json!([{
        "code": "SOURCE_ERROR",
        "sourceId": omitted,
        "message": "source unavailable",
    }]);
    serde_json::to_vec(&body).unwrap()
}

pub(super) fn directory_server(responses: Vec<Vec<u8>>) -> (String, JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let mut requests = Vec::new();
        for response in responses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                assert!(headers.len() + line.len() < 8192);
                headers.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let length = headers.lines().find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().unwrap())
            });
            let request = if headers.starts_with("GET /api/v1/sources ") {
                Value::Null
            } else {
                assert!(headers.starts_with("POST /api/v1/sources/batch "));
                let length = length.unwrap();
                assert!(length <= 8192);
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                serde_json::from_slice(&body).unwrap()
            };
            requests.push(request);
            drop(reader);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", response.len()).unwrap();
            stream.write_all(&response).unwrap();
        }
        requests
    });
    (format!("http://{address}"), worker)
}

#[test]
fn discovered_directory_survives_single_source_refresh_and_empty_retry() {
    let (url, server) = directory_server(vec![
        catalog(),
        FIXTURE_BATCH_JSON.to_vec(),
        batch("rust-blog", false),
        batch("rust-blog", true),
        batch("rust-blog", true),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(format!("{url}/")),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    state.selected_source = ALL_SOURCES.to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let after_all_refresh = state.feed_items.clone();
    let after_first = state.source_options.clone();
    assert_eq!(state.selected_source, ALL_SOURCES);
    state.selected_source = "rust-blog".into();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let after_single_source = state.source_options.clone();
    let single_source_items = state.feed_items.clone();
    assert_eq!(state.selected_source, "rust-blog");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(!single_source_items.is_empty());
    assert_eq!(after_single_source.len(), 2);
    assert_eq!(after_single_source[0].name, "Discovered Hacker News");
    assert_eq!(after_single_source[1].name, "Rust Blog");
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let after_empty = state.source_options.clone();
    let selected_after_empty = state.selected_source.clone();
    assert!(state.feed_items.is_empty());
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(after_empty, after_single_source);
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let requests = server.join().unwrap();
    assert_eq!(requests[0], Value::Null);
    assert_eq!(requests[1]["sources"], json!(["hackernews", "rust-blog"]));
    assert_eq!(requests[2]["sources"], json!(["rust-blog"]));
    assert_eq!(requests[3]["sources"], json!(["rust-blog"]));
    assert_eq!(requests[4]["sources"], json!(["rust-blog"]));
    let ids = |sources: &[crate::feed::SourceOption]| {
        sources
            .iter()
            .map(|source| source.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&after_first), ["hackernews", "rust-blog"]);
    assert_eq!(after_first[0].name, "Discovered Hacker News");
    assert_eq!(after_first[1].name, "Rust Blog");
    assert_eq!(after_all_refresh.len(), 4);
    assert!(
        after_all_refresh
            .iter()
            .any(|item| item.source_ids.contains("hackernews"))
    );
    assert!(
        after_all_refresh
            .iter()
            .any(|item| item.source_ids.contains("rust-blog"))
    );
    assert_eq!(state.feed_items.len(), 0);
    assert_eq!(ids(&after_empty), ["hackernews", "rust-blog"]);
    assert_eq!(selected_after_empty, "rust-blog");
    assert_eq!(state.source_options, after_empty);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(state.feed_items.is_empty());
}

#[test]
fn all_source_partial_batch_keeps_the_previous_feed() {
    let (url, server) = directory_server(vec![
        catalog(),
        partial_batch_with_omitted_source("rust-blog"),
    ]);
    let previous_item = FeedItem::new(
        "old-item",
        "Previous article",
        "https://example.test/articles/old-item",
        "2026-12-20T01:00:00Z",
        "hackernews",
    );
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = ALL_SOURCES.to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let requests = server.join().unwrap();

    assert_eq!(requests[1]["sources"], json!(["hackernews", "rust-blog"]));
    assert_eq!(state.feed_items, vec![previous_item]);
    assert!(matches!(state.status, FeedStatus::RemoteDegraded(_)));
    assert!(state.status.label().contains("rust-blog"));
}

#[test]
fn empty_enabled_directory_clears_the_feed_without_posting_a_default_source() {
    let (url, server) = directory_server(vec![empty_catalog()]);
    let previous_item = FeedItem::new(
        "old-item",
        "Previous article",
        "https://example.test/articles/old-item",
        "2026-12-20T01:00:00Z",
        "hackernews",
    );
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    assert!(state.source_options.is_empty());
    assert_eq!(state.selected_source, ALL_SOURCES);

    state.begin_remote_refresh();
    let requests = server.join().unwrap();

    assert_eq!(requests, [Value::Null]);
    assert!(state.feed_items.is_empty());
    assert!(state.source_options.is_empty());
    assert_eq!(state.status, FeedStatus::RemoteNoSources);
}

#[test]
fn all_source_batch_accepts_the_maximum_one_hundred_sources() {
    let source_ids = enabled_source_ids(100);
    let (url, server) = directory_server(vec![
        catalog_with_enabled_sources(&source_ids),
        empty_batch_for_sources(&source_ids),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };

    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.source_options.len(), 100);
    state.selected_source = ALL_SOURCES.to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));

    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0], Value::Null);
    assert_eq!(requests[1]["sources"], json!(source_ids));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(state.feed_items.is_empty());
}

#[test]
fn all_sources_refresh_splits_one_hundred_and_one_without_changing_the_directory() {
    let source_ids = enabled_source_ids(101);
    let (url, server) = directory_server(vec![
        catalog_with_enabled_sources(&source_ids),
        empty_batch_for_sources(&source_ids[..100]),
        empty_batch_for_sources(&source_ids[100..]),
    ]);
    let previous_item = FeedItem::new(
        "old-item",
        "Previous article",
        "https://example.test/articles/old-item",
        "2026-12-20T01:00:00Z",
        "hackernews",
    );
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        feed_items: vec![previous_item.clone()],
        ..State::default()
    };

    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.source_options.len(), 101);
    let directory = state.source_options.clone();
    state.selected_source = ALL_SOURCES.to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));

    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0], Value::Null);
    assert_eq!(requests[1]["sources"], json!(&source_ids[..100]));
    assert_eq!(requests[2]["sources"], json!(&source_ids[100..]));
    for request in &requests[1..] {
        assert!(request["sources"].as_array().unwrap().len() <= 100);
    }
    assert!(state.feed_items.is_empty());
    assert_eq!(state.source_options, directory);
    assert_eq!(state.selected_source, ALL_SOURCES);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
}

#[test]
fn same_endpoint_empty_result_keeps_an_explicit_feed_source_selection() {
    let (url, server) = directory_server(vec![
        batch("hackernews", false),
        batch("hackernews", true),
        batch("hackernews", true),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = "hackernews".into();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let selected_after_empty = state.selected_source.clone();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let requests = server.join().unwrap();
    assert_eq!(selected_after_empty, "hackernews");
    assert_eq!(requests[0]["sources"], json!(["hackernews"]));
    assert_eq!(requests[1]["sources"], json!(["hackernews"]));
    assert_eq!(requests[2]["sources"], json!(["hackernews"]));
}

#[test]
fn rediscovery_updates_directory_and_preserves_all_sources_selection() {
    let (url, server) = directory_server(vec![
        catalog(),
        updated_catalog(),
        batch("github-release", false),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = ALL_SOURCES.to_owned();

    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.selected_source, ALL_SOURCES);
    assert_eq!(
        state
            .source_options
            .iter()
            .map(|source| (source.id.as_str(), source.name.as_str()))
            .collect::<Vec<_>>(),
        [
            ("hackernews", "Updated Hacker News"),
            ("github-release", "GitHub Releases"),
        ]
    );

    state.selected_source = "github-release".into();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let requests = server.join().unwrap();
    assert_eq!(requests[0], Value::Null);
    assert_eq!(requests[1], Value::Null);
    assert_eq!(requests[2]["sources"], json!(["github-release"]));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
}

#[test]
fn a_different_endpoint_cannot_reuse_discovered_names_or_sources() {
    let (first_url, first_server) = directory_server(vec![catalog()]);
    let (second_url, second_server) = directory_server(vec![batch("hackernews", false)]);
    let mut state = State {
        remote_base_url: TextEdit::new(first_url),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.source_options.len(), 2);
    state.remote_base_url = TextEdit::new(second_url);
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(first_server.join().unwrap(), [Value::Null]);
    assert_eq!(
        second_server.join().unwrap()[0]["sources"],
        json!(["hackernews"])
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.source_options.len(), 1);
    assert_eq!(state.source_options[0].id, "hackernews");
    assert_eq!(state.source_options[0].name, "hackernews");
}

#[test]
fn a_changed_endpoint_does_not_send_an_old_explicit_source_id() {
    let (first_url, first_server) = directory_server(vec![catalog()]);
    let (second_url, second_server) = directory_server(vec![batch("hackernews", false)]);
    let mut state = State {
        remote_base_url: TextEdit::new(first_url),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = "rust-blog".into();
    state.remote_base_url = TextEdit::new(second_url);

    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let first_requests = first_server.join().unwrap();
    let second_requests = second_server.join().unwrap();

    assert_eq!(first_requests, [Value::Null]);
    assert_eq!(second_requests[0]["sources"], json!(["hackernews"]));
}

#[test]
fn connect_after_crawler_uses_the_matching_remote_directory() {
    let sources = vec!["hackernews".to_owned(), "rust-blog".to_owned()];
    let (url, server) = directory_server(vec![catalog(), empty_batch_for_sources(&sources)]);
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    crate::crawler_all_sources::all_sources_scene(&mut state);
    assert!(
        state
            .wait_and_poll_crawler_worker(Duration::from_secs(3))
            .unwrap()
    );
    state.selected_source = "github-commit".to_owned();
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("remote-refresh");
    runtime.frame(0.0);
    assert!(poll_until_changed(
        &mut runtime.state,
        Duration::from_secs(3)
    ));
    let requests = server.join().unwrap();
    assert_eq!(requests[1]["sources"], json!(sources));
    assert_eq!(runtime.state.selected_source, ALL_SOURCES);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    runtime.state.prepare_crawler_quit();
    let worker = runtime.state.crawler_worker.take().unwrap();
    assert!(
        crate::crawler_worker::tests::join_worker_for_test(worker, Duration::from_secs(3))
            .unwrap()
            .1
    );
}

#[test]
fn connect_after_crawler_does_not_send_a_local_source_to_a_different_endpoint() {
    let (first_url, first_server) = directory_server(vec![catalog()]);
    let (second_url, second_server) = directory_server(vec![batch("hackernews", false)]);
    let mut state = State {
        remote_base_url: TextEdit::new(first_url),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    crate::crawler_all_sources::all_sources_scene(&mut state);
    assert!(
        state
            .wait_and_poll_crawler_worker(Duration::from_secs(3))
            .unwrap()
    );
    state.selected_source = "github-commit".to_owned();
    state.remote_base_url = TextEdit::new(second_url);
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(first_server.join().unwrap(), [Value::Null]);
    assert_eq!(
        second_server.join().unwrap()[0]["sources"],
        json!(["hackernews"])
    );
    assert_eq!(state.selected_source, ALL_SOURCES);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    state.prepare_crawler_quit();
    let worker = state.crawler_worker.take().unwrap();
    assert!(
        crate::crawler_worker::tests::join_worker_for_test(worker, Duration::from_secs(3))
            .unwrap()
            .1
    );
}
