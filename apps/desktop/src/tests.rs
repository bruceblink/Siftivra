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
        let catalog =
            crate::remote_transport_tests::batch_catalog(std::slice::from_ref(&response_body));
        let (mut stream, _) =
            crate::remote_transport_tests::accept_business_with_catalog(&listener, Some(&catalog));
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
        let (mut stream, _) = crate::remote_transport_tests::accept_business(&listener);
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

fn sample_item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Sample title",
        "https://example.test/sample",
        "2026-12-20T00:00:00Z",
        "sample-source",
    )
}

mod interaction;
mod remote_state;
mod remote_wire;
mod scroll;
mod scroll_filtered;
