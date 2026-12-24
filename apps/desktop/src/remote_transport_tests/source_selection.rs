use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rune::{Env, Runtime, TextEdit};

use super::sample_item;
use crate::state::State;

fn click(runtime: &mut Runtime<State>, key: &str) {
    runtime.frame(0.0);
    runtime.click(key);
    runtime.frame(0.0);
}

#[test]
fn returning_to_source_does_not_accept_its_old_feed_request() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.refresh_fixture();
    state.selected_source = "hackernews".into();
    let previous_items = state.feed_items.clone();
    let previous_sources = state.source_options.clone();
    let previous_status = state.status.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        started_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        Ok(vec![sample_item("obsolete")])
    });
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );

    // Selecting the current source must leave the request alone.
    click(&mut runtime, "source-hackernews");
    assert!(runtime.state.has_remote_work());
    click(&mut runtime, "source-rust-blog");
    click(&mut runtime, "source-hackernews");
    assert_eq!(runtime.state.selected_source, "hackernews");
    release_tx.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while runtime.state.active_remote_worker_count() != 0 || runtime.state.has_remote_work() {
        runtime.state.poll_remote();
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    runtime.state.poll_remote();
    assert_eq!(runtime.state.feed_items, previous_items);
    assert_eq!(runtime.state.source_options, previous_sources);
    assert_eq!(runtime.state.status, previous_status);
}

#[test]
fn selecting_source_does_not_cancel_directory_discovery() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.refresh_fixture();
    let sources = state.source_options.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    state.begin_source_discovery_with(move |_| {
        started_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        Ok(sources)
    });
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    click(&mut runtime, "source-rust-blog");
    assert!(runtime.state.has_remote_work());
    release_tx.send(()).unwrap();
    assert!(super::poll_until_changed(
        &mut runtime.state,
        Duration::from_secs(3)
    ));
    assert_eq!(runtime.state.selected_source, "rust-blog");
    assert_eq!(
        runtime.state.status,
        crate::feed::FeedStatus::RemoteSourcesRefreshed
    );
}

#[test]
fn returning_to_source_does_not_start_a_queued_feed() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.refresh_fixture();
    state.selected_source = "hackernews".into();
    let previous = state.feed_items.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let mut releases = Vec::new();
    for _ in 0..2 {
        let started = started_tx.clone();
        let (release, released) = mpsc::channel();
        releases.push(release);
        state.begin_remote_refresh_with(move |_| {
            started.send(()).unwrap();
            released.recv_timeout(Duration::from_secs(5)).unwrap();
            Ok(vec![sample_item("obsolete")])
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    let (queued_tx, queued_rx) = mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        queued_tx.send(()).unwrap();
        Ok(vec![sample_item("queued")])
    });
    assert!(state.pending_remote_request.is_some());
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    click(&mut runtime, "source-rust-blog");
    click(&mut runtime, "source-hackernews");
    assert!(!runtime.state.has_remote_work());
    for release in releases {
        release.send(()).unwrap();
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while runtime.state.active_remote_worker_count() != 0 {
        runtime.state.poll_remote();
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    runtime.state.poll_remote();
    assert!(queued_rx.try_recv().is_err());
    assert_eq!(runtime.state.feed_items, previous);
}
