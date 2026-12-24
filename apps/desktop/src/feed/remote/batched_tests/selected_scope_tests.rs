use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use rune::TextEdit;

use super::{Reply, ids, read_request, write_response};
use crate::feed::{ALL_SOURCES, FeedStatus, SourceOption};
use crate::state::State;
use crate::ui::filtered_items;

fn server(request_count: usize) -> (String, thread::JoinHandle<Vec<Vec<String>>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let worker = thread::spawn(move || {
        let mut requests = Vec::new();
        while requests.len() < request_count {
            let (stream, _) = crate::remote_transport_tests::accept_business(&listener);
            let sources = read_request(&stream);
            write_response(stream, &sources, Reply::Complete);
            requests.push(sources);
        }
        requests
    });
    (format!("http://{address}"), worker)
}

fn connected_state(url: &str, sources: &[String]) -> State {
    let node = siftivra_api::RemoteNodeIdentity::new(url, "test-node").unwrap();
    let options: Vec<_> = sources
        .iter()
        .map(|id| SourceOption {
            id: id.clone(),
            name: id.clone(),
        })
        .collect();
    State {
        remote_base_url: TextEdit::new(url.to_owned()),
        remote_feed_endpoint: Some(url.to_owned()),
        remote_feed_node: Some(node.clone()),
        remote_source_directory_node: Some(node.clone()),
        remote_source_directory: Some((url.to_owned(), options.clone())),
        reading_scope: crate::state::node_reading_scope(&node),
        source_options: options,
        selected_source: ALL_SOURCES.to_owned(),
        ..State::default()
    }
}

fn refresh(state: &mut State) {
    state.begin_remote_refresh();
    let deadline = Instant::now() + Duration::from_secs(10);
    while state.status == FeedStatus::RemoteLoading {
        state.poll_remote();
        assert!(Instant::now() < deadline, "refresh timed out");
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
}

#[test]
fn repeated_full_refresh_preserves_the_512_selected_directory_ids() {
    let mut sources = ids(512);
    sources[0] = "v2ex".into();
    let (url, worker) = server(13);
    let mut state = connected_state(&url, &sources);
    for _ in 0..2 {
        refresh(&mut state);
        assert_eq!(state.source_options.len(), 512);
        assert!(
            !state
                .source_options
                .iter()
                .any(|source| source.id == "v2ex-share")
        );
        assert_eq!(state.feed_items.len(), 512);
        assert_eq!(filtered_items(&state.feed_items, "v2ex", "").len(), 1);
        let selected = filtered_items(&state.feed_items, "v2ex", "");
        assert_eq!(
            selected[0].representative_source_id.as_deref(),
            Some("v2ex-share")
        );
        assert!(filtered_items(&state.feed_items, "v2ex-share", "").is_empty());
    }
    state.selected_source = "v2ex".into();
    refresh(&mut state);
    assert_eq!(state.selected_source, "v2ex");
    assert_eq!(state.source_options.len(), 512);
    assert_eq!(filtered_items(&state.feed_items, "v2ex", "").len(), 1);
    let requests = worker.join().unwrap();
    assert_eq!(requests[12], ["v2ex-share"]);
}

#[test]
fn selecting_both_directory_ids_keeps_both_filters_available() {
    let sources = vec!["v2ex".to_owned(), "v2ex-share".to_owned()];
    let (url, worker) = server(3);
    let mut state = connected_state(&url, &sources);
    refresh(&mut state);
    assert_eq!(state.source_options.len(), 2);
    assert_eq!(state.feed_items.len(), 1);
    for selected in &sources {
        assert_eq!(filtered_items(&state.feed_items, selected, "").len(), 1);
    }
    for selected in &sources {
        state.selected_source = selected.clone();
        refresh(&mut state);
        assert_eq!(state.selected_source, *selected);
        assert_eq!(state.source_options.len(), 2);
        assert_eq!(filtered_items(&state.feed_items, selected, "").len(), 1);
    }
    assert!(
        worker
            .join()
            .unwrap()
            .iter()
            .all(|request| request == &["v2ex-share"])
    );
}
