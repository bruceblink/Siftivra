use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use rusqlite::Connection;
use siftivra_core::reading::ReadingStatus;

use super::{TempDatabase, notify, reading_scope};
use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker::{self, Notify};
use crate::state::{PersistenceState, State};

struct PollObservation {
    worker_terminated: bool,
    persistence_state: PersistenceState,
    workers_quiesced: bool,
}

fn start_with_inline_poll(
    path: std::path::PathBuf,
) -> (Arc<Mutex<State>>, mpsc::Receiver<PollObservation>) {
    let state = Arc::new(Mutex::new(State {
        persistence_path: Some(path.clone()),
        ..State::default()
    }));
    let (notification_sender, notification_receiver) = mpsc::channel();
    let weak_state = Arc::downgrade(&state);
    let notify: Notify = Arc::new(move || {
        let Some(state) = weak_state.upgrade() else {
            return;
        };
        let mut state = state
            .lock()
            .expect("lock state inside the worker notification");
        let worker_terminated = state
            .reading_persistence
            .as_ref()
            .is_some_and(reading_persistence_worker::Handle::is_terminated);
        state.poll_reading_persistence();
        state.poll_history_persistence();
        notification_sender
            .send(PollObservation {
                worker_terminated,
                persistence_state: state.persistence_state,
                workers_quiesced: state.persistence_workers_quiesced(),
            })
            .expect("main test thread is waiting for worker notifications");
    });
    {
        let mut state = state.lock().expect("lock state before worker startup");
        state.persistence_notify = Some(Arc::clone(&notify));
        assert!(state.start_persistence_workers(path, notify));
    }
    (state, notification_receiver)
}

fn wait_for_state(state: &Arc<Mutex<State>>, target: PersistenceState) {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let ready = {
            let mut state = state
                .lock()
                .expect("lock state while waiting for persistence");
            state.poll_reading_persistence();
            state.poll_history_persistence();
            state.persistence_state == target
                && (target != PersistenceState::Ready || state.reading_pending_updates.is_empty())
        };
        if ready {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "persistence state did not reach {target:?}: {:?}",
            {
                let state = state.lock().expect("lock state after worker timeout");
                (
                    state.persistence_state,
                    state.reading_persistence_ready,
                    state.history_persistence_ready,
                    state.reading_persistence_error.clone(),
                    state.history_persistence_error.clone(),
                    state.reading_pending_updates.len(),
                    state.persistence_workers_quiesced(),
                )
            }
        );
        thread::yield_now();
    }
}

fn stop_workers(state: &Arc<Mutex<State>>) {
    state
        .lock()
        .expect("lock state before stopping workers")
        .rollover_persistence_session();
    wait_for_state(state, PersistenceState::Ready);
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let quiesced = {
            let mut state = state.lock().expect("lock state while stopping workers");
            state.poll_reading_persistence();
            state.poll_history_persistence();
            state.persistence_workers_quiesced()
        };
        if quiesced {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "persistence workers did not stop"
        );
        thread::yield_now();
    }
}

#[test]
fn starting_buffers_reading_update_until_both_workers_are_ready() {
    let database = TempDatabase::new();
    {
        let mut persistence =
            ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
                .unwrap();
        persistence
            .set("starting-article", ReadingStatus::Read, 10)
            .unwrap();
    }

    let notify = notify();
    let mut state = State {
        persistence_path: Some(database.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(database.path.clone(), notify));
    assert_eq!(state.persistence_state, PersistenceState::Starting);

    assert!(state.set_reading_status("starting-article", ReadingStatus::Saved));
    assert_eq!(
        state.reading_pending_updates[&(reading_scope("desktop"), "starting-article".into())]
            .queued_generation,
        None,
        "an optimistic update waits while either worker starts"
    );

    let state = Arc::new(Mutex::new(state));
    wait_for_state(&state, PersistenceState::Ready);
    assert_eq!(
        state
            .lock()
            .expect("lock state to verify the queued update")
            .reading_status("starting-article"),
        ReadingStatus::Saved
    );
    stop_workers(&state);
    let reopened = ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
        .expect("reopen reading database after the startup update");
    assert_eq!(
        reopened.status("starting-article").unwrap(),
        ReadingStatus::Saved
    );
}

fn assert_saved_after_retry_and_reopen(
    database: &TempDatabase,
    state: &Arc<Mutex<State>>,
    article: &str,
) {
    {
        let mut state = state.lock().expect("lock state to apply the user update");
        state.persistence_path = Some(database.path.clone());
        assert!(state.retry_persistence());
    }
    wait_for_state(state, PersistenceState::Ready);
    assert_eq!(
        state
            .lock()
            .expect("lock state to verify the recovered update")
            .reading_status(article),
        ReadingStatus::Saved
    );
    stop_workers(state);

    let reopened = ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
        .expect("reopen recovered reading database");
    assert_eq!(reopened.status(article).unwrap(), ReadingStatus::Saved);
}

#[test]
fn failed_open_notification_quiesces_worker_before_retry() {
    let database = TempDatabase::new();
    {
        let mut persistence =
            ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
                .unwrap();
        persistence
            .set("startup-retry-article", ReadingStatus::Read, 10)
            .unwrap();
    }
    let invalid_path = super::blocking_path();
    let (state, notifications) = start_with_inline_poll(invalid_path.clone());
    let deadline = Instant::now() + Duration::from_secs(2);
    let failure = loop {
        let observation = notifications
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("worker publishes the storage failure and actual join");
        if observation.persistence_state == PersistenceState::Unavailable
            && observation.workers_quiesced
        {
            break observation;
        }
    };

    assert!(
        failure.worker_terminated,
        "retry follows the actual worker join"
    );
    assert_eq!(failure.persistence_state, PersistenceState::Unavailable);
    assert!(
        failure.workers_quiesced,
        "retry is available in the same UI poll"
    );
    {
        let mut state = state
            .lock()
            .expect("lock state to verify and queue the user update");
        assert!(state.reading_persistence_error.is_some());
        assert!(state.set_reading_status("startup-retry-article", ReadingStatus::Saved));
    }
    assert_saved_after_retry_and_reopen(&database, &state, "startup-retry-article");
    std::fs::remove_dir(&invalid_path).unwrap();
}

#[test]
fn sqlite_write_failure_notification_preserves_update_and_allows_retry() {
    let database = TempDatabase::new();
    let (state, notifications) = start_with_inline_poll(database.path.clone());
    wait_for_state(&state, PersistenceState::Ready);

    let connection = Connection::open(&database.path).unwrap();
    connection
        .execute_batch(
            "CREATE TRIGGER reject_retry_article
             BEFORE INSERT ON reading_state
             WHEN NEW.article_key = 'sqlite-retry-article'
             BEGIN SELECT RAISE(ABORT, 'controlled read-state write failure'); END;",
        )
        .unwrap();
    {
        let mut state = state.lock().expect("lock state for the user Save action");
        assert!(state.set_reading_status("sqlite-retry-article", ReadingStatus::Saved));
    }

    let mut failure_worker_terminated = false;
    let quiesced_failure = loop {
        let observation = notifications
            .recv_timeout(Duration::from_secs(2))
            .expect("worker publishes the SQLite write failure");
        if observation.persistence_state == PersistenceState::Unavailable {
            failure_worker_terminated |= observation.worker_terminated;
            if observation.workers_quiesced {
                break observation;
            }
        }
    };
    assert!(
        failure_worker_terminated,
        "SQLite failure closes worker before notify"
    );
    assert!(
        quiesced_failure.workers_quiesced,
        "failed SQLite worker is ready for retry"
    );
    {
        let state = state
            .lock()
            .expect("lock state to verify the failure context");
        assert!(
            state
                .reading_persistence_error
                .as_deref()
                .is_some_and(|error| error.contains("controlled read-state write failure"))
        );
        assert_eq!(
            state.reading_status("sqlite-retry-article"),
            ReadingStatus::Saved,
            "the accepted user action remains visible after the failed write"
        );
        assert_eq!(
            state.reading_pending_updates
                [&(reading_scope("desktop"), "sqlite-retry-article".into())]
                .status,
            ReadingStatus::Saved
        );
    }

    connection
        .execute_batch("DROP TRIGGER reject_retry_article;")
        .unwrap();
    drop(connection);
    assert_saved_after_retry_and_reopen(&database, &state, "sqlite-retry-article");
}
