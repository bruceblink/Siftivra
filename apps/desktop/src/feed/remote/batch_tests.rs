use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use siftivra_api::UreqTransport;

use super::load_remote_items_for_sources_with_transport;
use crate::remote_feed_result::RemoteFeedResult;

fn response(sources: &[String], partial: bool, stale: bool) -> Value {
    let data: Vec<_> = sources
        .iter()
        .map(|source| {
            let items: Vec<_> = (0..20)
                .map(|index| {
                    let url = if index == 0 && source == "source-000" {
                        "https://www.example.test/shared#top".to_owned()
                    } else if index == 0 && source == "source-001" {
                        "https://example.test/shared".to_owned()
                    } else {
                        format!("https://example.test/{source}/{index}")
                    };
                    json!({"id": format!("{source}-{index}"), "title": "Article", "url": url,
                        "pubDate": "2026-12-20T01:00:00Z"})
                })
                .collect();
            json!({"id": source, "status": if stale { "stale-cache" } else { "success" },
                "name": source, "updatedTime": 1797735600000_u64, "items": items})
        })
        .collect();
    let ids: Vec<_> = if partial {
        sources
            .iter()
            .map(String::as_str)
            .chain(["missing"])
            .collect()
    } else {
        sources.iter().map(String::as_str).collect()
    };
    json!({"data": data, "meta": {"generatedAt": 1797735600000_u64,
        "requestedSourceCount": ids.len(), "resolvedSourceCount": sources.len(),
        "partial": partial, "omittedSourceIds": if partial { vec!["missing"] } else { vec![] },
        "itemCount": sources.len() * 20, "unfilteredItemCount": sources.len() * 20,
        "filters": {"sourceIds": ids, "columns": [], "types": [], "limit": 20}},
        "errors": if partial { vec![json!({"code": "SOURCE_ERROR", "sourceId": "missing", "message": "unavailable"})] } else { vec![] }})
}

fn load_body(
    sources: &[String],
    partial: bool,
    response: Value,
) -> Result<RemoteFeedResult, String> {
    let body = serde_json::to_vec(&response).unwrap();
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let mut reader = BufReader::new(&stream);
        let mut length = None;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some((name, value)) = line.split_once(':')
                && name.eq_ignore_ascii_case("content-length")
            {
                length = Some(value.trim().parse::<usize>().unwrap());
            }
        }
        let mut request = vec![0; length.unwrap()];
        reader.read_exact(&mut request).unwrap();
        write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
        stream.write_all(&body).unwrap();
    });
    let mut requested = sources.to_vec();
    if partial {
        requested.push("missing".to_owned());
    }
    let result = load_remote_items_for_sources_with_transport(
        &format!("http://{address}"),
        &requested,
        &mut UreqTransport::new(),
    );
    server.join().unwrap();
    result
}

fn load(sources: &[String], partial: bool, stale: bool) -> RemoteFeedResult {
    load_body(sources, partial, response(sources, partial, stale)).unwrap()
}

#[test]
fn legal_large_batch_keeps_all_sources_and_stable_order() {
    let mut sources: Vec<_> = (0..100).map(|i| format!("source-{i:03}")).collect();
    let RemoteFeedResult::Complete(items) = load(&sources, false, false) else {
        panic!("complete batch expected")
    };
    assert_eq!(items.len(), 1_999);
    let shared = items
        .iter()
        .find(|item| item.url == "https://example.test/shared")
        .unwrap();
    assert_eq!(
        shared
            .source_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["source-000", "source-001"]
    );
    sources.reverse();
    let RemoteFeedResult::Complete(reversed) = load(&sources, false, false) else {
        panic!("complete batch expected")
    };
    assert_eq!(items, reversed);
}

#[test]
fn large_batch_preserves_partial_and_stale_results() {
    let sources = ["source-000".to_owned(), "source-001".to_owned()];
    let RemoteFeedResult::Stale(items) = load(&sources, false, true) else {
        panic!("stale batch expected")
    };
    assert_eq!(items.len(), 39);
    let RemoteFeedResult::Degraded(degraded) = load(&sources, true, true) else {
        panic!("degraded batch expected")
    };
    assert_eq!(degraded.items, items);
    assert_eq!(degraded.omitted_source_ids, ["missing"]);
    assert_eq!(degraded.errors.len(), 1);
}

#[test]
fn conflicting_ids_for_different_urls_reject_batch_and_keep_previous_feed() {
    use siftivra_core::feed::FeedItem;

    use crate::feed::FeedStatus;
    use crate::state::State;

    let sources = ["source-000".to_owned(), "source-001".to_owned()];
    let mut body = response(&sources, false, false);
    body["data"][0]["items"][0]["id"] = json!("shared-id");
    body["data"][1]["items"][0]["id"] = json!("shared-id");
    body["data"][1]["items"][0]["url"] = json!("https://example.test/different");
    let result = load_body(&sources, false, body);
    assert_eq!(
        result.as_ref().unwrap_err(),
        "remote feed contains conflicting article IDs for different URLs"
    );
    let previous = FeedItem::new(
        "previous",
        "Previous",
        "https://example.test/old",
        "2026-12-20T01:00:00Z",
        "source-000",
    );
    let mut state = State {
        feed_items: vec![previous.clone()],
        ..State::default()
    };
    state.apply_remote_result(result);
    assert_eq!(state.feed_items, [previous]);
    assert!(
        matches!(state.status, FeedStatus::RemoteError(error) if error.contains("conflicting article IDs"))
    );
}
