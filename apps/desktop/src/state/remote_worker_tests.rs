use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use super::{MAX_ACTIVE_REMOTE_REQUESTS, State, Workspace};
use crate::feed::{FeedStatus, SourceOption};

fn item(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        format!("Synthetic {id}"),
        format!("https://example.test/{id}"),
        "2026-12-20T03:00:00Z",
        "fixture",
    )
}

fn blocked_loader(
    id: &'static str,
    started: mpsc::Sender<()>,
    release: mpsc::Receiver<()>,
    done: mpsc::Sender<()>,
    active: Arc<AtomicUsize>,
    maximum: Arc<AtomicUsize>,
) -> impl FnOnce(&str) -> Result<Vec<FeedItem>, String> + Send + 'static {
    move |_| {
        let active_now = active.fetch_add(1, Ordering::AcqRel) + 1;
        maximum.fetch_max(active_now, Ordering::AcqRel);
        started.send(()).expect("worker started signal receiver");
        release.recv().expect("worker release signal");
        active.fetch_sub(1, Ordering::AcqRel);
        done.send(()).expect("worker done signal receiver");
        Ok(vec![item(id)])
    }
}

fn wait_until(mut predicate: impl FnMut() -> bool, description: &str) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while !predicate() {
        assert!(
            Instant::now() < deadline,
            "timed out waiting for {description}"
        );
        thread::yield_now();
    }
}

#[test]
fn remote_workers_cap_actual_bodies_and_keep_only_the_latest_pending_read() {
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    let (first_started, first_started_rx) = mpsc::channel();
    let (first_release, first_release_rx) = mpsc::channel();
    let (first_done, first_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "old-first",
        first_started,
        first_release_rx,
        first_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    first_started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("first body starts");

    let (second_started, second_started_rx) = mpsc::channel();
    let (second_release, second_release_rx) = mpsc::channel();
    let (second_done, second_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "old-second",
        second_started,
        second_release_rx,
        second_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    second_started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("second body uses the remaining slot");

    let (obsolete_started, obsolete_started_rx) = mpsc::channel();
    let (_obsolete_release, obsolete_release_rx) = mpsc::channel();
    let (obsolete_done, _obsolete_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "obsolete-pending",
        obsolete_started,
        obsolete_release_rx,
        obsolete_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));

    let (latest_started, latest_started_rx) = mpsc::channel();
    let (latest_release, latest_release_rx) = mpsc::channel();
    let (latest_done, latest_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "latest-pending",
        latest_started,
        latest_release_rx,
        latest_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    assert_eq!(
        state.active_remote_worker_count(),
        MAX_ACTIVE_REMOTE_REQUESTS
    );
    assert!(state.has_remote_work());
    assert!(obsolete_started_rx.try_recv().is_err());
    assert!(latest_started_rx.try_recv().is_err());

    first_release.send(()).expect("release first body");
    first_done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("first body exits");
    let start_deadline = Instant::now() + Duration::from_secs(2);
    while latest_started_rx.try_recv().is_err() {
        state.poll_remote();
        assert!(
            Instant::now() < start_deadline,
            "latest pending body did not start"
        );
        thread::yield_now();
    }
    assert!(obsolete_started_rx.try_recv().is_err());

    second_release.send(()).expect("release second body");
    second_done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("second body exits");
    latest_release.send(()).expect("release latest body");
    latest_done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("latest body exits");
    wait_until(
        || {
            state.poll_remote();
            state.active_remote_worker_count() == 0 && state.remote_result.is_none()
        },
        "latest result and all worker slots to settle",
    );

    assert_eq!(maximum.load(Ordering::Acquire), 2);
    assert_eq!(active.load(Ordering::Acquire), 0);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items, vec![item("latest-pending")]);
}

#[test]
fn workspace_switch_discards_pending_read_and_waits_for_cancelled_bodies() {
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    let (first_started, first_started_rx) = mpsc::channel();
    let (first_release, first_release_rx) = mpsc::channel();
    let (first_done, first_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "first",
        first_started,
        first_release_rx,
        first_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    first_started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("first body starts");

    let (second_started, second_started_rx) = mpsc::channel();
    let (second_release, second_release_rx) = mpsc::channel();
    let (second_done, second_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "second",
        second_started,
        second_release_rx,
        second_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    second_started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("second body starts");

    let (pending_started, pending_started_rx) = mpsc::channel();
    let (_pending_release, pending_release_rx) = mpsc::channel();
    let (pending_done, _pending_done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "must-be-cancelled",
        pending_started,
        pending_release_rx,
        pending_done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    state.set_workspace(Workspace::History);
    assert!(!state.has_remote_work());
    assert_eq!(
        state.active_remote_worker_count(),
        MAX_ACTIVE_REMOTE_REQUESTS
    );

    first_release.send(()).expect("release first body");
    second_release.send(()).expect("release second body");
    first_done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("first body exits");
    second_done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("second body exits");
    wait_until(
        || state.active_remote_worker_count() == 0,
        "cancelled worker bodies to exit",
    );
    assert!(pending_started_rx.try_recv().is_err());
    assert_eq!(maximum.load(Ordering::Acquire), 2);
    assert_eq!(active.load(Ordering::Acquire), 0);
    assert_eq!(state.workspace, Workspace::History);
}

#[test]
fn leaving_feed_restores_the_last_status_after_a_cancelled_refresh() {
    let mut state = State {
        status: FeedStatus::Stale,
        feed_items: vec![item("cached")],
        ..State::default()
    };
    let (started, started_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let (done, done_rx) = mpsc::channel();
    let active = Arc::new(AtomicUsize::new(0));
    let maximum = Arc::new(AtomicUsize::new(0));

    state.begin_remote_refresh_with(blocked_loader(
        "cancelled-refresh",
        started,
        release_rx,
        done,
        Arc::clone(&active),
        Arc::clone(&maximum),
    ));
    started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("remote refresh starts");
    state.set_workspace(Workspace::ReadingList);

    release.send(()).expect("release cancelled request");
    done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("cancelled request exits");
    wait_until(
        || state.active_remote_worker_count() == 0,
        "cancelled refresh to release its slot",
    );
    state.poll_remote();

    assert_eq!(state.workspace, Workspace::ReadingList);
    assert_eq!(state.status, FeedStatus::Stale);
    assert_eq!(state.feed_items, [item("cached")]);
    assert!(state.remote_result.is_none());
}

#[test]
fn leaving_feed_restores_the_last_status_after_cancelled_source_discovery() {
    let previous_status = FeedStatus::RemoteRefreshed;
    let mut state = State {
        status: previous_status.clone(),
        feed_items: vec![item("cached")],
        source_options: vec![SourceOption {
            id: "cached-source".to_owned(),
            name: "Cached source".to_owned(),
        }],
        ..State::default()
    };
    let (started, started_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let (done, done_rx) = mpsc::channel();
    state.begin_source_discovery_with(move |_| {
        started.send(()).expect("discovery started receiver");
        release_rx.recv().expect("discovery release receiver");
        done.send(()).expect("discovery done receiver");
        Ok(vec![SourceOption {
            id: "cancelled-source".to_owned(),
            name: "Cancelled source".to_owned(),
        }])
    });
    started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("source discovery starts");
    state.set_workspace(Workspace::Hidden);

    release
        .send(())
        .expect("release cancelled source discovery");
    done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("cancelled source discovery exits");
    wait_until(
        || state.active_remote_worker_count() == 0,
        "cancelled discovery to release its slot",
    );
    state.poll_remote();

    assert_eq!(state.workspace, Workspace::Hidden);
    assert_eq!(state.status, previous_status);
    assert_eq!(state.feed_items, [item("cached")]);
    assert_eq!(state.source_options[0].id, "cached-source");
    assert!(state.remote_result.is_none());
}

#[test]
fn panicking_worker_releases_its_slot_before_waking_the_state() {
    let (woken, woken_rx) = mpsc::channel();
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    state.set_waker(Arc::new(move || {
        woken.send(()).expect("remote worker wake receiver");
    }));
    state.begin_remote_refresh_with(|_| -> Result<Vec<FeedItem>, String> {
        panic!("synthetic loader panic")
    });

    woken_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("panic completion wakes the state");
    assert!(state.poll_remote());
    assert_eq!(state.active_remote_worker_count(), 0);
    assert!(state.remote_result.is_none());
    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
}

#[test]
fn cancelled_read_remains_owned_until_its_thread_is_joined() {
    let mut state = State::default();
    let (started, started_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let (done, done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "cancelled",
        started,
        release_rx,
        done,
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    ));
    started_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    state.cancel_remote_refresh();
    assert!(!state.has_remote_work());

    let watches = state.stop_remote_workers();
    assert_eq!(watches.len(), 1);
    assert!(!crate::persistence_lifecycle::wait_for_joins(
        &watches,
        Instant::now()
    ));
    release.send(()).unwrap();
    done_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(crate::persistence_lifecycle::wait_for_joins(
        &watches,
        Instant::now() + Duration::from_secs(2)
    ));
}

#[test]
fn accepted_quit_stops_read_admission_and_keeps_blocked_joins_unreaped() {
    let mut state = State::default();
    let (started, started_rx) = mpsc::channel();
    let (release, release_rx) = mpsc::channel();
    let (done, done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(blocked_loader(
        "blocked",
        started,
        release_rx,
        done,
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    ));
    started_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let watches = state.stop_remote_workers();
    assert_eq!(watches.len(), 1);
    assert!(!crate::persistence_lifecycle::wait_for_joins(
        &watches,
        Instant::now() + Duration::from_millis(10)
    ));
    let (unexpected, unexpected_rx) = mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        unexpected.send(()).unwrap();
        Ok(vec![item("must-not-start")])
    });
    assert!(!state.has_remote_work());
    assert!(unexpected_rx.try_recv().is_err());
    release.send(()).unwrap();
    done_rx.recv_timeout(Duration::from_secs(1)).unwrap();
    assert!(crate::persistence_lifecycle::wait_for_joins(
        &watches,
        Instant::now() + Duration::from_secs(2)
    ));
    assert!(state.stop_remote_workers().is_empty());
}

#[test]
fn rune_quit_waits_for_remote_join_and_reports_timeout_without_losing_ownership() {
    use rune::{AppSpec, Env, QuitCleanupStatus, QuitReason, QuitResponse};

    for release_before_deadline in [true, false] {
        let mut state = State::default();
        let (started, started_rx) = mpsc::channel();
        let (release, release_rx) = mpsc::channel();
        let (done, done_rx) = mpsc::channel();
        state.begin_remote_refresh_with(blocked_loader(
            "shutdown",
            started,
            release_rx,
            done,
            Arc::new(AtomicUsize::new(0)),
            Arc::new(AtomicUsize::new(0)),
        ));
        started_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        let active = Arc::clone(&state.active_remote_workers);
        let mut runtime = AppSpec::new("Remote shutdown", (120.0, 80.0), State::default, |_, _| {
            rune::el()
        })
        .with_state(state)
        .on_close(crate::state::on_window_close)
        .on_quit_request_with_reason(crate::state::on_quit_request_with_reason)
        .on_quit_cleanup(Duration::from_secs(2), crate::state::on_quit_cleanup)
        .headless_runtime((120.0, 80.0), Env::default());
        assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
        if release_before_deadline {
            release.send(()).unwrap();
            done_rx.recv_timeout(Duration::from_secs(1)).unwrap();
        }
        wait_until(
            || {
                runtime.frame(0.0);
                runtime.quit_cleanup_status() == QuitCleanupStatus::Completed
            },
            "Rune cleanup completion",
        );
        if release_before_deadline {
            wait_until(|| active.load(Ordering::Acquire) == 0, "joined read");
        } else {
            assert_eq!(active.load(Ordering::Acquire), 1);
            release.send(()).unwrap();
            done_rx.recv_timeout(Duration::from_secs(1)).unwrap();
            wait_until(|| active.load(Ordering::Acquire) == 0, "late joined read");
        }
    }
}
