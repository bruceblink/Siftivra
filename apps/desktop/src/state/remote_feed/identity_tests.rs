use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rune::{Env, Runtime, TextEdit};
use serde_json::{Value, json};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{FIXTURE_REMOTE_BATCH_JSON, FeedStatus, SourceOption};
use crate::state::State;

fn batch(source: &str, id: &str, url: &str, stale: bool) -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(FIXTURE_REMOTE_BATCH_JSON).unwrap();
    body["data"][0]["id"] = json!(source);
    body["data"][0]["status"] = if stale {
        json!("stale-cache")
    } else {
        json!("success")
    };
    let mut item = body["data"][0]["items"][0].clone();
    item["id"] = json!(id);
    item["url"] = json!(url);
    body["data"][0]["items"] = json!([item]);
    body["meta"]["itemCount"] = json!(1);
    body["meta"]["unfilteredItemCount"] = json!(1);
    body["meta"]["filters"]["sourceIds"] = json!([source]);
    serde_json::to_vec(&body).unwrap()
}

fn server(responses: Vec<Vec<u8>>) -> (String, JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let handle = thread::spawn(move || {
        let mut catalog: Value =
            serde_json::from_slice(&crate::remote_transport_tests::batch_catalog(&responses))
                .unwrap();
        let template = catalog["data"]["sources"][0].clone();
        let mut ids = std::collections::BTreeSet::new();
        for response in &responses {
            if let Ok(body) = serde_json::from_slice::<Value>(response)
                && let Some(sources) = body["meta"]["filters"]["sourceIds"].as_array()
            {
                ids.extend(sources.iter().filter_map(Value::as_str).map(str::to_owned));
            }
        }
        if !ids.is_empty() {
            catalog["data"]["sources"] = json!(
                ids.iter()
                    .map(|id| {
                        let mut source = template.clone();
                        source["id"] = json!(id);
                        source["name"] = json!(id);
                        source["title"] = json!(id);
                        source
                    })
                    .collect::<Vec<_>>()
            );
            catalog["meta"]["sourceCount"] = json!(ids.len());
        }
        let catalog = serde_json::to_vec(&catalog).unwrap();
        let mut requests = Vec::new();
        for body in responses {
            let (mut stream, _) = crate::remote_transport_tests::accept_business_with_catalog(
                &listener,
                Some(&catalog),
            );
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
            let mut headers = String::new();
            loop {
                let mut line = String::new();
                assert!(reader.read_line(&mut line).unwrap() > 0);
                headers.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let length = headers
                .lines()
                .find_map(|line| {
                    let (name, value) = line.split_once(':')?;
                    name.eq_ignore_ascii_case("content-length")
                        .then(|| value.trim().parse::<usize>().unwrap())
                })
                .unwrap();
            let mut request = vec![0; length];
            reader.read_exact(&mut request).unwrap();
            requests.push(serde_json::from_slice(&request).unwrap());
            drop(reader);
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
            stream.write_all(&body).unwrap();
        }
        requests
    });
    (url, handle)
}

fn wait(state: &mut State) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if state.poll_remote() {
            return;
        }
        thread::sleep(Duration::from_millis(5));
    }
    panic!("remote request did not settle");
}

fn connect(state: &mut State, url: &str) {
    state.remote_base_url = TextEdit::new(url);
    if state
        .remote_source_directory_node
        .as_ref()
        .is_none_or(|node| node.endpoint() != url)
    {
        state.begin_source_discovery();
        wait(state);
        assert!(matches!(
            state.status,
            FeedStatus::RemoteSourcesRefreshed | FeedStatus::RemoteSourcesPendingConnection
        ));
    }
    state.begin_remote_refresh();
    wait(state);
}

#[test]
fn canonical_url_changes_are_rejected_before_any_feed_state_changes() {
    let (url, server) = server(vec![
        batch(
            "hackernews",
            "shared",
            "https://example.test/articles/a",
            false,
        ),
        batch(
            "hackernews",
            "shared",
            "https://www.example.test/articles/a?utm_source=test#part",
            false,
        ),
        batch(
            "hackernews",
            "shared",
            "https://example.test/articles/b",
            false,
        ),
        batch(
            "hackernews",
            "shared",
            "https://example.test/articles/b",
            true,
        ),
        b"invalid JSON".to_vec(),
    ]);
    let mut state = State::default();
    connect(&mut state, &url);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(state.set_reading_status("shared", ReadingStatus::Saved));
    connect(&mut state, &url);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items[0].url, "https://example.test/articles/a");
    assert_eq!(state.reading_status("shared"), ReadingStatus::Saved);
    state.selected_item = Some("shared".into());
    state.feed_scroll_offset = 123.0;
    state.feed_scroll_scope = "previous-scope".into();
    let previous = state.feed_items.clone();
    let sources = state.source_options.clone();
    let scope = state.reading_scope.clone();
    for _ in 0..3 {
        connect(&mut state, &url);
        let FeedStatus::RemoteError(error) = &state.status else {
            panic!("expected conflict or request error")
        };
        assert!(!error.contains("https://"));
        assert_eq!(state.feed_items, previous);
        assert_eq!(state.source_options, sources);
        assert_eq!(state.reading_scope, scope);
        assert_eq!(state.selected_item.as_deref(), Some("shared"));
        assert_eq!(state.feed_scroll_offset, 123.0);
        assert_eq!(state.feed_scroll_scope, "previous-scope");
        assert_eq!(state.reading_status("shared"), ReadingStatus::Saved);
    }
    assert_eq!(server.join().unwrap().len(), 5);
}

#[test]
fn a_different_source_with_the_same_id_cannot_inherit_reading_state() {
    let (url, server) = server(vec![
        batch("hackernews", "shared", "https://example.test/a", false),
        batch("rust-blog", "shared", "https://example.test/b", false),
        batch("rust-blog", "shared", "https://example.test/b", false),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(&url),
        ..State::default()
    };
    state.apply_remote_sources(
        url.clone(),
        Ok(vec![
            SourceOption {
                id: "hackernews".into(),
                name: "Hacker News".into(),
            },
            SourceOption {
                id: "rust-blog".into(),
                name: "Rust Blog".into(),
            },
        ]),
    );
    state.selected_source = "hackernews".into();
    connect(&mut state, &url);
    assert!(state.set_reading_status("shared", ReadingStatus::Saved));
    let previous = state.feed_items.clone();
    let sources = state.source_options.clone();
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    for _ in 0..2 {
        runtime.frame(0.0);
        runtime.click("source-rust-blog");
        runtime.frame(0.0);
        assert_eq!(runtime.state.selected_source, "rust-blog");
        runtime.click("refresh");
        wait(&mut runtime.state);
        runtime.frame(0.0);
        assert!(matches!(runtime.state.status, FeedStatus::RemoteError(_)));
        assert_eq!(runtime.state.selected_source, "rust-blog");
        assert!(runtime.state.retained_feed_source_fallback);
        assert_eq!(runtime.state.feed_items, previous);
        assert_eq!(runtime.state.source_options, sources);
        assert_eq!(runtime.state.reading_status("shared"), ReadingStatus::Saved);
        assert_eq!(crate::ui::filtered_items_for_state(&runtime.state).len(), 1);
        assert!(runtime.find("item-shared").is_some());
    }
    let requests = server.join().unwrap();
    assert_eq!(requests[0]["sources"], json!(["hackernews"]));
    assert_eq!(requests[1]["sources"], json!(["rust-blog"]));
    assert_eq!(requests[2]["sources"], json!(["rust-blog"]));
}

#[test]
fn a_different_endpoint_and_late_previous_result_do_not_share_identity() {
    let (first, first_server) = server(vec![batch(
        "hackernews",
        "shared",
        "https://example.test/a",
        false,
    )]);
    let (second, second_server) = server(vec![batch(
        "hackernews",
        "shared",
        "https://example.test/b",
        false,
    )]);
    let mut state = State::default();
    connect(&mut state, &first);
    assert!(state.set_reading_status("shared", ReadingStatus::Saved));
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        started_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        finished_tx.send(()).unwrap();
        Ok(vec![FeedItem::new(
            "shared",
            "Late",
            "https://example.test/late",
            "2026-12-20T03:00:00Z",
            "hackernews",
        )])
    });
    started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    connect(&mut state, &second);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items[0].url, "https://example.test/b");
    assert_eq!(state.reading_status("shared"), ReadingStatus::Unread);
    release_tx.send(()).unwrap();
    finished_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(!state.poll_remote());
    assert_eq!(state.feed_items[0].url, "https://example.test/b");
    assert_eq!(first_server.join().unwrap().len(), 1);
    assert_eq!(second_server.join().unwrap().len(), 1);
}
