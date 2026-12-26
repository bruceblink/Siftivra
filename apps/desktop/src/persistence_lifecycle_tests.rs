#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use rune::{AppSpec, CloseResponse, Env, QuitCleanupStatus, QuitReason, QuitResponse};
use siftivra_core::reading::ReadingStatus;

use crate::persistence_lifecycle::{WorkerJoin, wait_for_joins};
use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker_tests::{TempDatabase, notify, reading_scope};
use crate::state::{
    PersistenceState, State, on_quit_cleanup, on_quit_request_with_reason, on_window_close,
};

#[test]
fn test_owners_have_independent_capacity_and_reap_their_slots() {
    let mut workers = Vec::new();
    let mut releases = Vec::new();
    for _ in 0..8 {
        let (release, blocked) = mpsc::channel::<()>();
        workers.push(
            WorkerJoin::spawn("test-capacity", Arc::new(|| {}), move || {
                let _ = blocked.recv();
            })
            .unwrap(),
        );
        releases.push(release);
    }
    assert!(matches!(
        WorkerJoin::spawn("test-over-capacity", Arc::new(|| {}), || {}),
        Err(error) if error.contains("capacity is full")
    ));
    std::thread::spawn(|| {
        let worker = WorkerJoin::spawn("test-other-owner", Arc::new(|| {}), || {}).unwrap();
        let watch = worker.watch();
        drop(worker);
        assert!(wait_for_joins(
            &[watch],
            Instant::now() + Duration::from_secs(2)
        ));
    })
    .join()
    .unwrap();
    let watches = workers.iter().map(WorkerJoin::watch).collect::<Vec<_>>();
    drop(releases);
    drop(workers);
    assert!(wait_for_joins(
        &watches,
        Instant::now() + Duration::from_secs(2)
    ));
    let worker = WorkerJoin::spawn("test-reuse", Arc::new(|| {}), || {}).unwrap();
    let watch = worker.watch();
    drop(worker);
    assert!(wait_for_joins(
        &[watch],
        Instant::now() + Duration::from_secs(2)
    ));
}

#[test]
#[cfg(unix)]
fn timed_out_worker_remains_owned_until_its_resource_is_released_and_joined() {
    let (resource, mut peer) = UnixStream::pair().unwrap();
    let (release, blocked) = mpsc::channel();
    let worker = WorkerJoin::spawn("test-blocked", Arc::new(|| {}), move || {
        blocked.recv().unwrap();
        drop(resource);
    })
    .unwrap();
    let watch = worker.watch();
    drop(worker);
    assert!(!wait_for_joins(
        std::slice::from_ref(&watch),
        Instant::now() + Duration::from_millis(20)
    ));
    release.send(()).unwrap();
    assert!(wait_for_joins(
        &[watch],
        Instant::now() + Duration::from_secs(2)
    ));
    assert_eq!(peer.read(&mut [0]).unwrap(), 0);
}

#[test]
fn panicked_worker_is_joined_without_reporting_clean_recovery() {
    let worker = WorkerJoin::spawn("test-panic", Arc::new(|| {}), || {
        panic!("synthetic worker failure")
    })
    .unwrap();
    let watch = worker.watch();
    drop(worker);
    assert!(!wait_for_joins(
        std::slice::from_ref(&watch),
        Instant::now() + Duration::from_secs(2)
    ));
    assert!(!wait_for_joins(&[watch], Instant::now()));
}

fn exercise_rune_shutdown(close_window: bool) {
    let database = TempDatabase::new();
    let notify = notify();
    let mut state = State {
        persistence_path: Some(database.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(database.path.clone(), notify));
    let mut runtime = AppSpec::new(
        "Persistence lifecycle",
        (120.0, 80.0),
        State::default,
        |_, _| rune::el(),
    )
    .with_state(state)
    .on_close(on_window_close)
    .on_quit_request_with_reason(on_quit_request_with_reason)
    .on_quit_cleanup(Duration::from_secs(2), on_quit_cleanup)
    .headless_runtime((120.0, 80.0), Env::default());
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let mut ready = false;
        runtime.update(|state, _| {
            state.poll_reading_persistence();
            state.poll_history_persistence();
            ready = state.persistence_state == PersistenceState::Ready;
        });
        if ready {
            break;
        }
        assert!(Instant::now() < deadline, "workers failed to start");
        std::thread::yield_now();
    }
    runtime.update(|state, _| {
        assert!(state.set_reading_status("joined-article", ReadingStatus::Saved));
    });
    loop {
        let mut saved = false;
        runtime.update(|state, _| {
            state.poll_reading_persistence();
            state.poll_history_persistence();
            saved = state.reading_pending_updates.is_empty();
        });
        if saved {
            break;
        }
        assert!(Instant::now() < deadline, "reading write did not finish");
        std::thread::yield_now();
    }
    if close_window {
        assert_eq!(runtime.request_close(), CloseResponse::Close);
    }
    // The headless close hook closes the window without requesting app quit.
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
    while runtime.quit_cleanup_status() != QuitCleanupStatus::Completed {
        assert!(Instant::now() < deadline, "cleanup did not complete");
        runtime.frame(0.0);
        std::thread::yield_now();
    }
    let reopened =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop")).unwrap();
    assert_eq!(
        reopened.status("joined-article").unwrap(),
        ReadingStatus::Saved
    );
}

#[test]
fn rune_quit_joins_persistence_workers_before_cleanup_completes() {
    exercise_rune_shutdown(false);
}

#[test]
fn rune_last_window_close_joins_persistence_workers() {
    exercise_rune_shutdown(true);
}

#[test]
fn rune_session_end_does_not_wait_for_an_unconfirmed_reading_write() {
    let database = TempDatabase::new();
    let notify = notify();
    let mut state = State {
        persistence_path: Some(database.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(database.path.clone(), notify));
    let mut runtime = AppSpec::new("Session end", (120.0, 80.0), State::default, |_, _| {
        rune::el()
    })
    .with_state(state)
    .on_quit_request_with_reason(on_quit_request_with_reason)
    .on_quit_cleanup(Duration::from_secs(2), on_quit_cleanup)
    .headless_runtime((120.0, 80.0), Env::default());
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let mut ready = false;
        runtime.update(|state, _| {
            state.poll_reading_persistence();
            state.poll_history_persistence();
            ready = state.persistence_state == PersistenceState::Ready;
        });
        if ready {
            break;
        }
        assert!(Instant::now() < deadline, "workers failed to start");
        std::thread::yield_now();
    }
    runtime.update(|state, _| {
        assert!(state.set_reading_status("unconfirmed", ReadingStatus::Saved));
    });
    assert_eq!(
        runtime.request_quit(QuitReason::SessionEnd),
        QuitResponse::Quit
    );
    // SessionEnd skips Rune's cleanup token. Wait only in the test for the
    // supervisor to release its Outbox connection, without asserting this write survived.
    loop {
        if ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop")).is_ok() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "session-end worker did not release its profile"
        );
        std::thread::yield_now();
    }
}
