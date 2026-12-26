use std::net::TcpListener;
use std::sync::mpsc;
use std::time::Duration;

use rune::{Env, Runtime, TextEdit};
use serde_json::{Value, json};

use super::poll_until_changed;
use super::source_directory::{batch, catalog, directory_server, empty_catalog, node_only};
use crate::feed::{ALL_SOURCES, FIXTURE_BATCH_JSON, FeedStatus};
use crate::state::State;

fn no_sources() -> Vec<u8> {
    let mut body: Value = serde_json::from_slice(&catalog()).unwrap();
    body["data"]["sources"] = json!([]);
    body["data"]["columns"] = json!([]);
    body["meta"]["sourceCount"] = json!(0);
    body["meta"]["disabledCount"] = json!(0);
    body["meta"]["columnCount"] = json!(0);
    serde_json::to_vec(&body).unwrap()
}

fn click(runtime: &mut Runtime<State>, key: &str) {
    runtime.frame(0.0);
    if matches!(key, "remote-discover" | "remote-refresh") && runtime.find(key).is_none() {
        runtime.click("settings-open");
        runtime.frame(0.0);
    }
    runtime.click(key);
    runtime.frame(0.0);
}

fn wait(runtime: &mut Runtime<State>) {
    assert!(poll_until_changed(
        &mut runtime.state,
        Duration::from_secs(3)
    ));
    runtime.invalidate();
    runtime.frame(0.0);
    if runtime.find("settings-back").is_some() {
        click(runtime, "settings-back");
    }
}

fn runtime(url: &str) -> Runtime<State> {
    let mut state = State {
        remote_base_url: TextEdit::new(url),
        ..State::default()
    };
    state.refresh_fixture();
    Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    )
}

fn assert_no_sources_status(runtime: &Runtime<State>) {
    let panel = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("empty-state"))
        .expect("empty source status is exposed to accessibility");
    assert_eq!(panel.role, "status");
    assert_eq!(
        panel.label.as_deref(),
        Some(
            "No enabled sources are available for this service. Discover sources again after the service enables a source."
        )
    );
    assert!(runtime.state.status.label().contains("No enabled sources"));
}

#[test]
fn empty_and_disabled_catalogs_connect_and_refresh_without_a_batch() {
    for catalog in [no_sources(), empty_catalog()] {
        let (url, server) = directory_server(vec![catalog, node_only(), node_only(), node_only()]);
        let mut runtime = runtime(&url);
        click(&mut runtime, "remote-discover");
        wait(&mut runtime);
        assert!(runtime.state.source_options.is_empty());
        assert!(!runtime.state.feed_items.is_empty());

        click(&mut runtime, "remote-refresh");
        wait(&mut runtime);
        assert_eq!(runtime.state.status, FeedStatus::RemoteNoSources);
        assert_eq!(
            runtime.state.remote_feed_endpoint.as_deref(),
            Some(url.as_str())
        );
        assert!(runtime.state.feed_items.is_empty());
        assert!(runtime.state.source_options.is_empty());
        assert_eq!(runtime.state.selected_source, ALL_SOURCES);
        runtime.invalidate();
        runtime.frame(0.0);
        assert_no_sources_status(&runtime);
        for _ in 0..2 {
            click(&mut runtime, "refresh");
            wait(&mut runtime);
            assert_eq!(runtime.state.status, FeedStatus::RemoteNoSources);
            assert!(runtime.state.feed_items.is_empty());
            assert!(runtime.state.source_options.is_empty());
            assert!(!runtime.state.has_remote_work());
        }
        assert_eq!(server.join().unwrap(), [Value::Null]);
    }
}

#[test]
fn a_successful_empty_batch_is_distinct_from_no_enabled_sources() {
    let (url, server) = directory_server(vec![batch("hackernews", true)]);
    let mut runtime = runtime(&url);
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    // Polling the state outside a Rune handler must invalidate the view.
    runtime.invalidate();
    runtime.frame(0.0);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert!(!runtime.state.source_options.is_empty());
    assert!(runtime.find("empty-state").is_some());
    assert_eq!(server.join().unwrap()[0]["sources"], json!(["hackernews"]));
}

#[test]
fn refresh_after_discovery_clears_a_previously_populated_feed() {
    let (url, server) = directory_server(vec![
        catalog(),
        FIXTURE_BATCH_JSON.to_vec(),
        no_sources(),
        node_only(),
        node_only(),
    ]);
    let mut runtime = runtime(&url);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    runtime.state.selected_source = ALL_SOURCES.to_owned();
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    assert_eq!(runtime.state.feed_items.len(), 4);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    assert_eq!(runtime.state.feed_items.len(), 4);
    click(&mut runtime, "refresh");
    wait(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteNoSources);
    assert!(runtime.state.feed_items.is_empty());
    assert!(runtime.state.source_options.is_empty());
    click(&mut runtime, "refresh");
    wait(&mut runtime);
    assert!(!runtime.state.has_remote_work());
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0], Value::Null);
    assert_eq!(requests[1]["sources"], json!(["hackernews", "rust-blog"]));
    assert_eq!(requests[2], Value::Null);
}

#[test]
fn switching_to_an_empty_catalog_fences_old_work() {
    let (first, first_server) = directory_server(vec![catalog(), FIXTURE_BATCH_JSON.to_vec()]);
    let (second, second_server) = directory_server(vec![no_sources(), node_only()]);
    let mut runtime = runtime(&first);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    runtime.state.selected_source = ALL_SOURCES.to_owned();
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    let previous = runtime.state.feed_items.clone();
    runtime.state.remote_base_url = TextEdit::new(&second);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    assert_eq!(runtime.state.feed_items, previous);
    assert_eq!(
        runtime.state.remote_feed_endpoint.as_deref(),
        Some(first.as_str())
    );

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (finished_tx, finished_rx) = mpsc::channel();
    runtime.state.remote_base_url = TextEdit::new(&first);
    runtime.state.begin_remote_refresh_with(move |_| {
        started_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        finished_tx.send(()).unwrap();
        Ok(vec![])
    });
    started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    runtime.state.remote_base_url = TextEdit::new(&second);
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteNoSources);
    assert_eq!(
        runtime.state.remote_feed_endpoint.as_deref(),
        Some(second.as_str())
    );
    assert!(runtime.state.feed_items.is_empty());
    assert!(runtime.state.source_options.is_empty());
    release_tx.send(()).unwrap();
    finished_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(!runtime.state.poll_remote());
    assert!(runtime.state.feed_items.is_empty());
    assert_eq!(first_server.join().unwrap().len(), 2);
    assert_eq!(second_server.join().unwrap(), [Value::Null]);
}

#[test]
fn connected_empty_catalog_survives_discovery_of_another_service() {
    let (first, first_server) =
        directory_server(vec![no_sources(), node_only(), no_sources(), node_only()]);
    let (second, second_server) = directory_server(vec![catalog()]);
    let mut runtime = runtime(&first);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    assert_eq!(
        runtime.state.remote_feed_endpoint.as_deref(),
        Some(first.as_str())
    );

    runtime.state.remote_base_url = TextEdit::new(second);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    assert_eq!(
        runtime.state.status,
        FeedStatus::RemoteSourcesPendingConnection
    );
    assert!(runtime.state.source_options.is_empty());

    runtime.state.remote_base_url = TextEdit::new(first);
    for _ in 0..2 {
        click(&mut runtime, "refresh");
        wait(&mut runtime);
        assert_eq!(runtime.state.status, FeedStatus::RemoteNoSources);
        assert!(runtime.state.feed_items.is_empty());
        assert!(runtime.state.source_options.is_empty());
        assert!(!runtime.state.has_remote_work());
    }
    assert_eq!(first_server.join().unwrap(), [Value::Null, Value::Null]);
    assert_eq!(second_server.join().unwrap(), [Value::Null]);
}

#[test]
fn unknown_directory_keeps_offline_refresh_and_explicit_default_connect() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut runtime = runtime(&url);
    click(&mut runtime, "refresh");
    assert_eq!(runtime.state.status, FeedStatus::Refreshed);
    assert!(runtime.state.remote_feed_endpoint.is_none());
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock
    );

    drop(listener);
    let (url, server) = directory_server(vec![batch("hackernews", false)]);
    runtime.state.remote_base_url = TextEdit::new(url);
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(server.join().unwrap()[0]["sources"], json!(["hackernews"]));
}

#[test]
fn failed_other_service_discovery_keeps_the_connected_feed() {
    let (first, first_server) = directory_server(vec![
        catalog(),
        FIXTURE_BATCH_JSON.to_vec(),
        batch("rust-blog", false),
    ]);
    let (second, second_server) = directory_server(vec![b"invalid JSON".to_vec()]);
    let mut runtime = runtime(&first);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    runtime.state.selected_source = ALL_SOURCES.to_owned();
    click(&mut runtime, "remote-refresh");
    wait(&mut runtime);
    let previous = runtime.state.feed_items.clone();
    let sources = runtime.state.source_options.clone();
    runtime.state.remote_base_url = TextEdit::new(second);
    click(&mut runtime, "remote-discover");
    wait(&mut runtime);
    assert!(matches!(
        runtime.state.status,
        FeedStatus::RemoteSourcesError(_)
    ));
    assert_eq!(runtime.state.feed_items, previous);
    assert_eq!(runtime.state.source_options, sources);
    assert_eq!(
        runtime.state.remote_feed_endpoint.as_deref(),
        Some(first.as_str())
    );
    runtime.state.remote_base_url = TextEdit::new(first);
    runtime.state.selected_source = "rust-blog".into();
    click(&mut runtime, "refresh");
    wait(&mut runtime);
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(
        first_server.join().unwrap()[2]["sources"],
        json!(["rust-blog"])
    );
    assert_eq!(second_server.join().unwrap(), [Value::Null]);
}
