use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpListener;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use serde_json::{Value, json};

use crate::feed::{ALL_SOURCES, FIXTURE_BATCH_JSON, FeedStatus, SourceOption};
use crate::state::{FeedTimeRange, State};

const NOW_MS: u64 = 1_798_000_000_000;

fn server() -> (String, thread::JoinHandle<Vec<Value>>) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let worker = thread::spawn(move || {
        let mut requests = Vec::new();
        for _ in 0..2 {
            let deadline = Instant::now() + Duration::from_secs(5);
            let (mut stream, _) = loop {
                match listener.accept() {
                    Ok(connection) => break connection,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        assert!(Instant::now() < deadline, "missing batch request");
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("accept failed: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut reader = BufReader::new(&mut stream);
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
            let mut bytes = vec![0; length.unwrap()];
            reader.read_exact(&mut bytes).unwrap();
            requests.push(serde_json::from_slice::<Value>(&bytes).unwrap());
            drop(reader);
            let request = requests.last().unwrap();
            let ids = request["sources"].as_array().unwrap();
            let mut body: Value = serde_json::from_slice(FIXTURE_BATCH_JSON).unwrap();
            body["data"] = Value::Array(
                ids.iter()
                    .map(|id| {
                        json!({
                            "id": id, "name": id, "status": "empty",
                            "updatedTime": "2026-12-20T03:00:00Z", "items": []
                        })
                    })
                    .collect(),
            );
            body["meta"]["requestedSourceCount"] = json!(ids.len());
            body["meta"]["resolvedSourceCount"] = json!(ids.len());
            body["meta"]["itemCount"] = json!(0);
            body["meta"]["unfilteredItemCount"] = json!(0);
            body["meta"]["filters"]["sourceIds"] = json!(ids);
            body["meta"]["filters"]["since"] = request["since"].clone();
            let bytes = serde_json::to_vec(&body).unwrap();
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
            stream.write_all(&bytes).unwrap();
        }
        requests
    });
    (url, worker)
}

#[test]
fn time_ranges_compute_one_utc_millisecond_cutoff() {
    assert_eq!(FeedTimeRange::All.since_ms(NOW_MS), None);
    assert_eq!(
        FeedTimeRange::Day.since_ms(NOW_MS),
        Some(NOW_MS - 86_400_000)
    );
    assert_eq!(
        FeedTimeRange::ThreeDays.since_ms(NOW_MS),
        Some(NOW_MS - 259_200_000)
    );
    assert_eq!(
        FeedTimeRange::Week.since_ms(NOW_MS),
        Some(NOW_MS - 604_800_000)
    );
}

#[test]
fn selected_time_is_sent_only_on_explicit_refresh() {
    let (url, server) = server();
    let sources = (0..101)
        .map(|index| SourceOption {
            id: format!("source-{index:03}"),
            name: format!("Source {index:03}"),
        })
        .collect();
    let mut state = State {
        remote_base_url: TextEdit::new(url.clone()),
        remote_source_directory: Some((url, sources)),
        ..State::default()
    };
    state.selected_source = ALL_SOURCES.to_owned();
    let mut runtime = Runtime::new(state, crate::ui::view, (1200.0, 820.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.click("feed-time-day");
    runtime.frame(0.0);
    assert_eq!(runtime.state.feed_time_range, FeedTimeRange::Day);
    assert!(!runtime.state.has_remote_work());
    runtime.state.begin_remote_refresh_at(NOW_MS);
    let deadline = std::time::Instant::now() + Duration::from_secs(3);
    while !runtime.state.poll_remote() {
        assert!(std::time::Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(runtime.state.status, FeedStatus::RemoteRefreshed);
    let requests = server.join().unwrap();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0]["sources"].as_array().unwrap().len(), 100);
    assert_eq!(requests[1]["sources"].as_array().unwrap().len(), 1);
    for request in requests {
        assert_eq!(request["since"], json!(NOW_MS - 86_400_000));
    }
}

#[test]
fn changing_time_cancels_a_queued_feed_when_both_workers_are_busy() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.refresh_fixture();
    let previous_status = state.status.clone();
    let (started_tx, started_rx) = mpsc::channel();
    let mut releases = Vec::new();
    for _ in 0..2 {
        let started = started_tx.clone();
        let (release, released) = mpsc::channel();
        releases.push(release);
        state.begin_remote_refresh_with(move |_| {
            started.send(()).unwrap();
            let _ = released.recv_timeout(Duration::from_secs(5));
            Ok(Vec::new())
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    }
    let (queued_tx, queued_rx) = mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        queued_tx.send(()).unwrap();
        Ok(Vec::new())
    });
    assert!(state.pending_remote_request.is_some());
    state.select_feed_time_range(FeedTimeRange::Day);
    assert!(!state.has_remote_work());
    assert_eq!(state.status, previous_status);
    for release in releases {
        release.send(()).unwrap();
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while state.active_remote_worker_count() != 0 {
        state.poll_remote();
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
    state.poll_remote();
    assert!(queued_rx.try_recv().is_err());
    assert_eq!(state.status, previous_status);
}

#[test]
fn time_selection_is_keyboard_accessible_without_full_keyboard_access() {
    let mut runtime = Runtime::new(
        State::default(),
        crate::ui::view,
        (720.0, 475.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.set_full_keyboard_access(false);
    let mut focused = false;
    for _ in 0..128 {
        runtime.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        focused = runtime
            .elements()
            .into_iter()
            .any(|element| element.focused && element.key.as_deref() == Some("feed-time-week"));
        if focused {
            break;
        }
    }
    assert!(focused, "Tab did not reach the 7d control");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(runtime.state.feed_time_range, FeedTimeRange::Week);
    assert!(!runtime.state.has_remote_work());
}

#[test]
fn notices_distinguish_unloaded_and_empty_snapshots() {
    let mut state = State::default();
    state.select_feed_time_range(FeedTimeRange::Day);
    assert_eq!(
        state.feed_time_notice().as_deref(),
        Some("Refresh to load 24h.")
    );
    state.displayed_feed_time_range = Some(FeedTimeRange::All);
    assert_eq!(
        state.feed_time_notice().as_deref(),
        Some("Showing All time. Refresh to apply 24h.")
    );
    state.displayed_feed_time_range = Some(FeedTimeRange::Day);
    assert_eq!(state.feed_time_notice(), None);
}
