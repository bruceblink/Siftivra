use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};
use siftivra_api::UreqTransport;

use super::{REMOTE_FEED_REQUEST_ID, load_remote_items_for_sources_with_transport};
use crate::remote_feed_result::RemoteFeedResult;

mod diagnostic_ui_tests;
mod failed_batch_state_tests;
mod failed_batch_tests;
mod selected_scope_tests;

#[derive(Clone, Copy)]
enum Reply {
    Complete,
    Empty,
    Partial,
    OmittedWithoutError,
    OmitAllWithoutErrors,
    OmitAllWithErrors,
    Stale,
    Failure,
    Invalid,
    Disconnect,
    Shared,
}

fn ids(count: usize) -> Vec<String> {
    (0..count)
        .map(|index| format!("source-{index:03}"))
        .collect()
}

fn read_request(stream: &TcpStream) -> Vec<String> {
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut reader = BufReader::new(stream);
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
    let mut body = vec![0; length.unwrap()];
    reader.read_exact(&mut body).unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(body["limit"], 20);
    serde_json::from_value(body["sources"].clone()).unwrap()
}

fn response(sources: &[String], reply: Reply) -> Value {
    let omitted = if matches!(
        reply,
        Reply::OmitAllWithoutErrors | Reply::OmitAllWithErrors
    ) {
        sources.to_vec()
    } else if matches!(reply, Reply::Partial | Reply::OmittedWithoutError) {
        vec![sources.last().unwrap().clone()]
    } else {
        Vec::new()
    };
    let data: Vec<_> = sources
        .iter()
        .filter(|source| !omitted.contains(source))
        .map(|source| {
            let shared = matches!(reply, Reply::Shared);
            let empty = matches!(reply, Reply::Empty)
                || (shared && !["a-old", "z-new", "b-new"].contains(&source.as_str()));
            let items = if empty {
                Vec::new()
            } else {
                let url = if shared {
                    "https://example.test/shared".to_owned()
                } else {
                    format!("https://example.test/{source}")
                };
                let date = if shared && source == "a-old" {
                    "2026-12-19T01:00:00Z"
                } else {
                    "2026-12-20T01:00:00Z"
                };
                vec![json!({"id": source, "title": source, "url": url, "pubDate": date})]
            };
            let status = if empty {
                "empty"
            } else if matches!(reply, Reply::Stale) {
                "stale-cache"
            } else {
                "success"
            };
            json!({"id": source, "status": status, "name": source,
                "updatedTime": 1797735600000_u64, "items": items})
        })
        .collect();
    let count = data
        .iter()
        .map(|source| source["items"].as_array().unwrap().len())
        .sum::<usize>();
    let errors: Vec<_> = omitted
        .iter()
        .filter(|_| {
            !matches!(
                reply,
                Reply::OmittedWithoutError | Reply::OmitAllWithoutErrors
            )
        })
        .map(|source| json!({"code": "SOURCE_ERROR", "sourceId": source, "message": "unavailable"}))
        .collect();
    json!({"data": data, "meta": {"generatedAt": 1797735600000_u64,
        "requestedSourceCount": sources.len(), "resolvedSourceCount": data.len(),
        "partial": !omitted.is_empty(), "omittedSourceIds": omitted,
        "itemCount": count, "unfilteredItemCount": count,
        "filters": {"sourceIds": sources, "columns": [], "types": [], "limit": 20}},
        "errors": errors})
}

fn write_response(mut stream: TcpStream, sources: &[String], reply: Reply) {
    if matches!(reply, Reply::Disconnect) {
        return;
    }
    if matches!(reply, Reply::Failure) {
        stream
            .write_all(
                b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        return;
    }
    let body = if matches!(reply, Reply::Invalid) {
        b"{\"private-response-value\"".to_vec()
    } else {
        serde_json::to_vec(&response(sources, reply)).unwrap()
    };
    write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).unwrap();
    stream.write_all(&body).unwrap();
}

fn run(
    sources: &[String],
    replies: Vec<Reply>,
) -> (Result<RemoteFeedResult, String>, Vec<Vec<String>>) {
    let (result, requests) = run_detailed(sources, replies);
    (result.map_err(|error| error.to_string()), requests)
}

fn run_detailed(
    sources: &[String],
    replies: Vec<Reply>,
) -> (
    Result<RemoteFeedResult, crate::remote_feed_result::FeedLoadError>,
    Vec<Vec<String>>,
) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = thread::spawn(move || {
        replies
            .into_iter()
            .map(|reply| {
                let (stream, _) = listener.accept().unwrap();
                let sources = read_request(&stream);
                write_response(stream, &sources, reply);
                sources
            })
            .collect::<Vec<_>>()
    });
    let result = super::load_remote_items_for_sources_since_with_transport(
        &format!("http://{address}"),
        sources,
        None,
        &mut UreqTransport::new(),
    );
    (result, server.join().unwrap())
}

#[test]
fn source_budget_splits_requests_without_losing_sources() {
    for (count, sizes) in [
        (100, vec![100]),
        (101, vec![100, 1]),
        (201, vec![100, 100, 1]),
        (512, vec![100, 100, 100, 100, 100, 12]),
    ] {
        let sources = ids(count);
        let (result, requests) = run(&sources, vec![Reply::Complete; sizes.len()]);
        assert_eq!(requests.iter().map(Vec::len).collect::<Vec<_>>(), sizes);
        assert_eq!(requests.into_iter().flatten().collect::<Vec<_>>(), sources);
        let RemoteFeedResult::Complete(items) = result.unwrap() else {
            panic!("complete result expected");
        };
        assert_eq!(items.len(), count);
    }
}

#[test]
fn oversized_and_duplicate_sources_are_rejected_before_io() {
    let mut transport = UreqTransport::new();
    let oversized = ids(513);
    assert!(
        load_remote_items_for_sources_with_transport(
            "http://127.0.0.1:1",
            &oversized,
            &mut transport
        )
        .unwrap_err()
        .contains("512")
    );
    let mut duplicate = ids(101);
    duplicate[100] = duplicate[0].clone();
    assert!(
        load_remote_items_for_sources_with_transport(
            "http://127.0.0.1:1",
            &duplicate,
            &mut transport
        )
        .unwrap_err()
        .contains("duplicate source IDs")
    );
}

#[test]
fn selected_aliases_are_resolved_once_without_adding_unselected_aliases() {
    for (selected, expected) in [
        (vec!["v2ex".to_owned()], vec!["v2ex"]),
        (
            vec!["v2ex".to_owned(), "v2ex-share".to_owned()],
            vec!["v2ex", "v2ex-share"],
        ),
    ] {
        let (result, requests) = run(&selected, vec![Reply::Complete]);
        assert_eq!(requests, [vec!["v2ex-share".to_owned()]]);
        let RemoteFeedResult::Complete(items) = result.unwrap() else {
            panic!("complete result expected");
        };
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0]
                .source_ids
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            expected
        );
    }
    let (result, _) = run(&["v2ex-share".to_owned()], vec![Reply::Complete]);
    let RemoteFeedResult::Complete(items) = result.unwrap() else {
        panic!("complete result expected");
    };
    assert!(!items[0].source_ids.contains("v2ex"));
    assert!(items[0].source_ids.contains("v2ex-share"));
}

#[test]
fn aliases_separated_by_a_batch_boundary_keep_the_selected_scope() {
    let mut selected = ids(102);
    selected[0] = "v2ex".into();
    selected[101] = "v2ex-share".into();
    let (result, requests) = run(&selected, vec![Reply::Complete, Reply::Complete]);
    assert_eq!(requests.iter().map(Vec::len).collect::<Vec<_>>(), [100, 1]);
    assert_eq!(
        requests
            .iter()
            .flatten()
            .filter(|id| *id == "v2ex-share")
            .count(),
        1
    );
    assert!(!requests.iter().flatten().any(|id| id == "v2ex"));
    let RemoteFeedResult::Complete(items) = result.unwrap() else {
        panic!("complete result expected");
    };
    let item = items
        .iter()
        .find(|item| item.source_ids.contains("v2ex"))
        .unwrap();
    assert!(item.source_ids.contains("v2ex-share"));
    assert_eq!(items.len(), 101);
}

#[test]
fn disabled_redirect_is_not_rewritten_to_its_disabled_target() {
    let (result, requests) = run(&["qqvideo".to_owned()], vec![Reply::Partial]);
    assert_eq!(requests, [vec!["qqvideo".to_owned()]]);
    let RemoteFeedResult::Degraded(degraded) = result.unwrap() else {
        panic!("degraded result expected");
    };
    assert_eq!(degraded.omitted_source_ids, ["qqvideo"]);
    assert!(degraded.items.is_empty());
}

#[test]
fn omitted_alias_keeps_the_service_diagnostic_and_identifies_the_selection() {
    for reply in [Reply::Partial, Reply::OmittedWithoutError] {
        let (result, requests) = run(&["v2ex".to_owned()], vec![reply]);
        assert_eq!(requests, [vec!["v2ex-share".to_owned()]]);
        let RemoteFeedResult::Degraded(degraded) = result.unwrap() else {
            panic!("degraded result expected");
        };
        assert_eq!(degraded.omitted_source_ids, ["v2ex-share"]);
        assert_eq!(
            degraded.selected_aliases["v2ex-share"],
            ["v2ex".to_owned()].into()
        );
        if matches!(reply, Reply::Partial) {
            assert_eq!(degraded.errors[0].source_id.as_deref(), Some("v2ex-share"));
            assert_eq!(degraded.errors[0].message, "unavailable");
        } else {
            assert!(degraded.errors.is_empty());
        }
        assert!(degraded.label().contains("selected as v2ex (v2ex-share)"));
    }
}

#[test]
fn shared_url_uses_original_representatives_across_batches() {
    let mut sources = ids(101);
    sources[0] = "a-old".into();
    sources[99] = "z-new".into();
    sources[100] = "b-new".into();
    let (result, _) = run(&sources, vec![Reply::Shared, Reply::Shared]);
    let RemoteFeedResult::Complete(items) = result.unwrap() else {
        panic!("complete result expected");
    };
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].id, "b-new");
    assert_eq!(
        items[0]
            .source_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["a-old", "b-new", "z-new"]
    );
}

#[test]
fn later_batch_preserves_partial_stale_and_empty_metadata() {
    let sources = ids(101);
    let (result, _) = run(&sources, vec![Reply::Stale, Reply::Partial]);
    let RemoteFeedResult::Degraded(degraded) = result.unwrap() else {
        panic!("degraded result expected");
    };
    assert_eq!(degraded.items.len(), 100);
    assert_eq!(degraded.omitted_source_ids, ["source-100"]);
    assert_eq!(degraded.errors.len(), 1);
    let (result, _) = run(&sources, vec![Reply::Complete, Reply::Stale]);
    let RemoteFeedResult::Stale(items) = result.unwrap() else {
        panic!("stale result expected");
    };
    assert_eq!(items.len(), 101);
    let (result, _) = run(&sources, vec![Reply::Empty, Reply::Empty]);
    let RemoteFeedResult::Complete(items) = result.unwrap() else {
        panic!("complete empty result expected");
    };
    assert!(items.is_empty());
}

#[test]
fn later_batch_failure_or_invalid_response_returns_no_new_snapshot() {
    for reply in [Reply::Failure, Reply::Invalid] {
        let (result, requests) = run(&ids(201), vec![Reply::Complete, reply]);
        assert_eq!(requests.len(), 2);
        assert!(result.is_err());
        let previous = siftivra_core::feed::FeedItem::new(
            "previous",
            "Previous",
            "https://example.test/old",
            "2026-12-20T01:00:00Z",
            "old-source",
        );
        let mut state = crate::state::State {
            feed_items: vec![previous.clone()],
            ..crate::state::State::default()
        };
        state.apply_remote_result(result);
        assert_eq!(state.feed_items, [previous]);
    }
}

#[test]
fn cancellation_during_second_batch_stops_later_requests() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let server = thread::spawn(move || {
        let (first, _) = listener.accept().unwrap();
        let sources = read_request(&first);
        write_response(first, &sources, Reply::Complete);
        let (second, _) = listener.accept().unwrap();
        let sources = read_request(&second);
        entered_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        write_response(second, &sources, Reply::Complete);
        listener.set_nonblocking(true).unwrap();
        listener
    });
    let mut transport = UreqTransport::new();
    let mut control = transport.clone();
    let worker = thread::spawn(move || {
        load_remote_items_for_sources_with_transport(
            &format!("http://{address}"),
            &ids(201),
            &mut transport,
        )
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    control.cancel_request(REMOTE_FEED_REQUEST_ID);
    release_tx.send(()).unwrap();
    assert!(worker.join().unwrap().is_err());
    let listener = server.join().unwrap();
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}
