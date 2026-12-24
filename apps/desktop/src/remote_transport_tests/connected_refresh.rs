use std::net::TcpListener;
use std::time::Duration;

use rune::TextEdit;
use serde_json::json;

use super::poll_until_changed;
use super::source_directory::{
    batch, catalog, directory_server, empty_batch_for_sources, updated_catalog,
};
use crate::feed::{ALL_SOURCES, FIXTURE_BATCH_JSON, FeedStatus};
use crate::state::{State, Workspace};

fn click_refresh(runtime: &mut rune::Runtime<State>) {
    runtime.frame(0.0);
    runtime.click("refresh");
    runtime.frame(0.0);
}

fn wait_for_remote(runtime: &mut rune::Runtime<State>) {
    assert!(poll_until_changed(
        &mut runtime.state,
        Duration::from_secs(3)
    ));
}

#[test]
fn connected_refresh_uses_selected_remote_scope_after_empty_and_failure() {
    let (url, server) = directory_server(vec![
        catalog(),
        FIXTURE_BATCH_JSON.to_vec(),
        batch("rust-blog", true),
        b"invalid JSON".to_vec(),
        batch("rust-blog", false),
        FIXTURE_BATCH_JSON.to_vec(),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(format!("{url}/")),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = ALL_SOURCES.to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.remote_feed_endpoint.as_deref(), Some(url.as_str()));
    state.selected_source = "rust-blog".to_owned();
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );

    click_refresh(&mut runtime);
    wait_for_remote(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert!(runtime.state.feed_items.is_empty());
    assert_eq!(runtime.state.selected_source, "rust-blog");
    assert_eq!(runtime.state.source_options.len(), 2);

    click_refresh(&mut runtime);
    wait_for_remote(&mut runtime);
    assert!(matches!(runtime.state.status, FeedStatus::RemoteError(_)));
    assert!(runtime.state.feed_items.is_empty());
    assert_eq!(runtime.state.selected_source, "rust-blog");

    click_refresh(&mut runtime);
    wait_for_remote(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert!(!runtime.state.feed_items.is_empty());
    assert_eq!(runtime.state.source_options.len(), 2);

    runtime.state.selected_source = ALL_SOURCES.to_owned();
    click_refresh(&mut runtime);
    wait_for_remote(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    let requests = server.join().unwrap();
    assert_eq!(requests[0], serde_json::Value::Null);
    assert_eq!(requests[1]["sources"], json!(["hackernews", "rust-blog"]));
    for request in &requests[2..5] {
        assert_eq!(request["sources"], json!(["rust-blog"]));
    }
    assert_eq!(requests[5]["sources"], json!(["hackernews", "rust-blog"]));
}

#[test]
fn editing_endpoint_does_not_connect_or_replace_the_previous_feed() {
    let (url, server) = directory_server(vec![batch("hackernews", false)]);
    let mut state = State {
        remote_base_url: TextEdit::new(url.clone()),
        ..State::default()
    };
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let previous = state.feed_items.clone();
    assert!(!previous.is_empty());
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let other_url = format!("http://{}", listener.local_addr().unwrap());
    state.remote_base_url = TextEdit::new(other_url);
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    click_refresh(&mut runtime);
    assert!(matches!(runtime.state.status, FeedStatus::RemoteError(_)));
    assert_eq!(runtime.state.feed_items, previous);
    assert!(runtime.state.remote_result.is_none());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
    runtime.state.remote_base_url = TextEdit::new(format!("{url}/"));
    assert!(runtime.state.remote_endpoint_matches(&url));
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn discover_and_history_return_to_the_connected_feed_without_network() {
    let (url, server) = directory_server(vec![catalog(), batch("rust-blog", false)]);
    let mut state = State {
        remote_base_url: TextEdit::new(url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = "rust-blog".to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    let items = state.feed_items.clone();
    let sources = state.source_options.clone();
    let scope = state.reading_scope.clone();
    state.discover_fixture();
    state.set_workspace(Workspace::History);
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, items);
    assert_eq!(state.source_options, sources);
    assert_eq!(state.selected_source, "rust-blog");
    assert_eq!(state.reading_scope, scope);
    assert_eq!(state.remote_feed_endpoint.as_deref(), Some(url.as_str()));
    assert!(state.remote_result.is_none());
    state.set_workspace(Workspace::History);
    state.discover_fixture();
    state.set_workspace(Workspace::Feed);
    assert_eq!(state.feed_items, items);
    assert_eq!(state.source_options, sources);
    assert_eq!(state.selected_source, "rust-blog");
    assert_eq!(state.reading_scope, scope);
    assert_eq!(server.join().unwrap().len(), 2);
}

#[test]
fn failed_connect_does_not_enable_remote_refresh_after_workspace_switches() {
    let (url, server) = directory_server(vec![b"invalid JSON".to_vec()]);
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
    assert!(state.remote_feed_endpoint.is_none());
    state.discover_fixture();
    state.set_workspace(Workspace::Feed);
    assert!(state.remote_feed_endpoint.is_none());
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    click_refresh(&mut runtime);
    assert!(runtime.state.remote_result.is_none());
    assert_eq!(runtime.state.status, FeedStatus::Refreshed);
    assert_eq!(server.join().unwrap().len(), 1);
}

#[test]
fn discovering_another_service_preserves_the_connected_feed_and_its_directory() {
    let (a_url, a_server) = directory_server(vec![
        catalog(),
        FIXTURE_BATCH_JSON.to_vec(),
        batch("rust-blog", false),
    ]);
    let b_sources = vec!["hackernews".to_owned(), "github-release".to_owned()];
    let (b_url, b_server) = directory_server(vec![
        updated_catalog(),
        updated_catalog(),
        b"invalid JSON".to_vec(),
        updated_catalog(),
        empty_batch_for_sources(&b_sources),
    ]);
    let mut state = State {
        remote_base_url: TextEdit::new(a_url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = ALL_SOURCES.to_owned();
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    state.selected_source = "rust-blog".to_owned();
    let previous_sources = state.source_options.clone();
    let previous_items = state.feed_items.clone();
    state.remote_base_url = TextEdit::new(b_url.clone());
    state.begin_source_discovery();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.status, FeedStatus::RemoteSourcesPendingConnection);
    assert_eq!(state.source_options, previous_sources);
    assert_eq!(state.feed_items, previous_items);
    assert_eq!(state.selected_source, "rust-blog");

    state.remote_base_url = TextEdit::new(a_url.clone());
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    click_refresh(&mut runtime);
    wait_for_remote(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    let a_items = runtime.state.feed_items.clone();
    runtime.state.remote_base_url = TextEdit::new(b_url);
    runtime.state.begin_remote_refresh();
    wait_for_remote(&mut runtime);
    assert!(matches!(runtime.state.status, FeedStatus::RemoteError(_)));
    assert_eq!(runtime.state.feed_items, a_items);
    assert_eq!(runtime.state.source_options, previous_sources);
    assert_eq!(runtime.state.selected_source, "rust-blog");
    assert_eq!(
        runtime.state.remote_feed_endpoint.as_deref(),
        Some(a_url.as_str())
    );

    runtime.state.begin_remote_refresh();
    wait_for_remote(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert!(runtime.state.feed_items.is_empty());
    assert_eq!(runtime.state.selected_source, ALL_SOURCES);
    assert!(
        runtime
            .state
            .source_options
            .iter()
            .any(|s| s.id == "github-release")
    );
    assert!(
        !runtime
            .state
            .source_options
            .iter()
            .any(|s| s.id == "rust-blog")
    );
    let a_requests = a_server.join().unwrap();
    let b_requests = b_server.join().unwrap();
    assert_eq!(a_requests[2]["sources"], json!(["rust-blog"]));
    assert_eq!(b_requests[0], serde_json::Value::Null);
    assert_eq!(b_requests[1], serde_json::Value::Null);
    assert_eq!(
        b_requests[2]["sources"],
        json!(["hackernews", "github-release"])
    );
    assert_eq!(b_requests[3], serde_json::Value::Null);
    assert_eq!(
        b_requests[4]["sources"],
        json!(["hackernews", "github-release"])
    );
}

#[test]
fn default_refresh_does_not_connect_to_the_configured_endpoint() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let state = State {
        remote_base_url: TextEdit::new(format!("http://{}", listener.local_addr().unwrap())),
        ..State::default()
    };
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    click_refresh(&mut runtime);
    assert!(runtime.state.remote_feed_endpoint.is_none());
    assert!(runtime.state.remote_result.is_none());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );
}

#[test]
fn empty_first_connection_retries_the_same_source_without_discovery() {
    let (url, server) =
        directory_server(vec![batch("hackernews", true), batch("hackernews", false)]);
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    state.begin_remote_refresh();
    assert!(poll_until_changed(&mut state, Duration::from_secs(3)));
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert!(state.feed_items.is_empty());
    let mut runtime = rune::Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        rune::Env::new(true, 1.0),
    );
    click_refresh(&mut runtime);
    wait_for_remote(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert!(!runtime.state.feed_items.is_empty());
    let requests = server.join().unwrap();
    assert_eq!(requests[0]["sources"], json!(["hackernews"]));
    assert_eq!(requests[1]["sources"], json!(["hackernews"]));
}
