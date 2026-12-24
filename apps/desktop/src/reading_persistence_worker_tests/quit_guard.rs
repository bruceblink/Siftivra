use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use rune::{QuitReason, QuitResponse, Tx};
use siftivra_core::reading::ReadingStatus;

use super::{TempDatabase, reading_scope, scope};
use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker::{self, Notify};
use crate::state::{
    PendingQuitAction, PendingQuitState, PersistenceState, State, on_quit_request_with_reason,
};

fn notification_channel() -> (Notify, Receiver<()>) {
    let (sender, receiver) = mpsc::channel();
    (
        Arc::new(move || {
            let _ = sender.send(());
        }),
        receiver,
    )
}

fn wait_for_state(state: &mut State, notifications: &Receiver<()>, ready: impl Fn(&State) -> bool) {
    for _ in 0..8 {
        notifications
            .recv_timeout(Duration::from_secs(1))
            .expect("persistence worker should notify the UI poll");
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if ready(state) {
            return;
        }
    }
    panic!("persistence state did not reach the expected boundary");
}

#[test]
fn retrying_storage_during_quit_waits_for_write_ack_then_reissues_quit_once() {
    let database = TempDatabase::new();
    let (notify, notifications) = notification_channel();
    let mut state = State {
        persistence_state: PersistenceState::Unavailable,
        persistence_path: Some(database.path.clone()),
        persistence_notify: Some(notify),
        ..State::default()
    };
    assert!(state.set_reading_status("pending-article", ReadingStatus::Saved));
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    assert_eq!(
        state.pending_quit,
        PendingQuitState::DecisionRequired {
            reason: QuitReason::User
        }
    );

    assert!(state.retry_persistence());
    assert_eq!(
        state.pending_quit,
        PendingQuitState::Saving {
            reason: QuitReason::User,
            quit_reissue_sent: false
        }
    );
    wait_for_state(&mut state, &notifications, |state| {
        state.persistence_state == PersistenceState::Ready
            && state.reading_pending_updates.is_empty()
    });
    assert_eq!(state.persistence_state, PersistenceState::Ready);
    assert!(state.reading_pending_updates.is_empty());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(state.poll_pending_quit(), None);
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Quit
    );

    state.rollover_persistence_session();
    wait_for_state(
        &mut state,
        &notifications,
        State::persistence_workers_quiesced,
    );
    assert!(state.persistence_workers_quiesced());
    assert_eq!(
        ReadingPersistence::open(&database.path, scope())
            .unwrap()
            .status("pending-article")
            .unwrap(),
        ReadingStatus::Saved
    );
}

#[test]
fn unavailable_quit_cannot_discard_until_workers_are_quiesced() {
    let database = TempDatabase::new();
    let (notify, notifications) = notification_channel();
    let worker = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify,
        0,
    );
    let mut state = State {
        persistence_state: PersistenceState::Unavailable,
        persistence_path: Some(database.path.clone()),
        reading_persistence: Some(worker),
        ..State::default()
    };
    assert!(state.set_reading_status("pending-article", ReadingStatus::Saved));
    state.pending_quit = PendingQuitState::DecisionRequired {
        reason: QuitReason::User,
    };
    assert!(!state.discard_unsaved_reading_changes_and_quit());
    assert_eq!(state.reading_pending_updates.len(), 1);

    state.rollover_persistence_session();
    wait_for_state(
        &mut state,
        &notifications,
        State::persistence_workers_quiesced,
    );
    assert!(state.persistence_workers_quiesced());
    assert!(state.discard_unsaved_reading_changes_and_quit());
    assert!(state.reading_pending_updates.is_empty());
}
