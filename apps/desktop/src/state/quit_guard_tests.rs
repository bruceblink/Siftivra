use std::path::PathBuf;

use rune::{QuitReason, QuitResponse, Tx};
use siftivra_core::reading::ReadingStatus;

use super::{
    PendingQuitAction, PendingQuitState, PersistenceState, State, on_quit_request_with_reason,
};

fn pending_state(persistence_state: PersistenceState) -> State {
    let mut state = State {
        persistence_state,
        persistence_path: (persistence_state != PersistenceState::SessionOnly)
            .then(|| PathBuf::from("pending-reading.sqlite")),
        ..State::default()
    };
    assert!(state.set_reading_status("pending-article", ReadingStatus::Saved));
    assert_eq!(state.reading_pending_updates.len(), 1);
    state
}

fn request_quit(state: &mut State, reason: QuitReason) -> QuitResponse {
    on_quit_request_with_reason(state, reason, &mut Tx::default())
}

#[test]
fn session_only_quit_remains_immediate_without_pending_updates() {
    let mut state = State::default();

    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Quit
    );
    assert_eq!(state.pending_quit, PendingQuitState::Idle);
}

#[test]
fn pending_ready_updates_defer_quit_and_request_it_once_after_acknowledgement() {
    let mut state = pending_state(PersistenceState::Ready);

    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    assert_eq!(
        state.pending_quit,
        PendingQuitState::Saving {
            reason: QuitReason::User,
            quit_reissue_sent: false
        }
    );
    assert_eq!(state.poll_pending_quit(), None);

    state.reading_pending_updates.clear();
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(
        state.pending_quit,
        PendingQuitState::Saving {
            reason: QuitReason::User,
            quit_reissue_sent: true
        }
    );
    assert_eq!(state.poll_pending_quit(), None);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Quit
    );
    assert_eq!(state.pending_quit, PendingQuitState::Idle);
}

#[test]
fn durable_outbox_admission_allows_quit_while_main_store_apply_is_pending() {
    let mut state = pending_state(PersistenceState::OutboxOnly);
    state
        .reading_pending_updates
        .values_mut()
        .next()
        .expect("one pending update")
        .durably_queued = true;

    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Quit
    );
    assert_eq!(state.reading_pending_updates.len(), 1);
    assert_eq!(state.pending_quit, PendingQuitState::Idle);
}

#[test]
fn unknown_write_offers_retry_or_quit_without_waiting_forever() {
    let mut state = pending_state(PersistenceState::OutboxOnly);
    state
        .reading_unknown_operation_ids
        .insert("synthetic-unknown-operation".to_owned());

    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::DecisionRequired { .. }
    ));
    assert!(state.quit_with_unresolved_reading_state());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(
        state.pending_quit,
        PendingQuitState::Saving {
            reason: QuitReason::User,
            quit_reissue_sent: true,
        }
    );
}

#[test]
fn admission_deadline_is_not_extended_by_repeated_quit_and_can_be_cancelled() {
    let mut state = pending_state(PersistenceState::Ready);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    let deadline = state.pending_quit_deadline.expect("admission deadline");
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    assert_eq!(state.pending_quit_deadline, Some(deadline));
    state.pending_quit_deadline = Some(std::time::Instant::now());
    assert_eq!(state.poll_pending_quit(), None);
    assert_eq!(
        state.pending_quit,
        PendingQuitState::AdmissionTimedOut {
            reason: QuitReason::User
        }
    );
    assert!(state.cancel_pending_quit());
    assert_eq!(state.poll_pending_quit(), Some(PendingQuitAction::Cancel));
    assert!(state.reading_actions_enabled());
    assert_eq!(state.reading_pending_updates.len(), 1);
}

#[test]
fn admission_timeout_requires_explicit_quit_and_preserves_durable_updates() {
    let mut state = pending_state(PersistenceState::Ready);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    state.pending_quit_deadline = Some(std::time::Instant::now());
    assert_eq!(state.poll_pending_quit(), None);
    assert!(state.quit_after_admission_timeout());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert!(state.reading_pending_updates.is_empty());
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Quit
    );
}

#[test]
fn unavailable_updates_offer_cancel_or_explicit_discard_and_quit() {
    let mut state = pending_state(PersistenceState::Unavailable);
    state.reading_persistence_error = Some("storage unavailable".to_owned());

    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    assert_eq!(
        state.pending_quit,
        PendingQuitState::DecisionRequired {
            reason: QuitReason::User
        }
    );
    assert_eq!(
        state.reading_persistence_error.as_deref(),
        Some("storage unavailable")
    );

    assert!(state.cancel_pending_quit());
    assert_eq!(state.pending_quit, PendingQuitState::CancelDeferredQuit);
    assert_eq!(state.poll_pending_quit(), Some(PendingQuitAction::Cancel));
    assert_eq!(state.pending_quit, PendingQuitState::Idle);
    assert_eq!(state.reading_pending_updates.len(), 1);

    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );
    assert_eq!(
        state.pending_quit,
        PendingQuitState::DecisionRequired {
            reason: QuitReason::User
        }
    );
    assert!(state.discard_unsaved_reading_changes_and_quit());
    assert!(state.reading_pending_updates.is_empty());
    assert_eq!(state.persistence_state, PersistenceState::Unavailable);
    assert_eq!(
        state.reading_persistence_error.as_deref(),
        Some("storage unavailable")
    );
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(state.poll_pending_quit(), None);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Quit
    );
}

#[test]
fn update_quit_reason_is_preserved_when_pending_writes_finish() {
    let mut state = pending_state(PersistenceState::Ready);
    assert_eq!(
        request_quit(&mut state, QuitReason::Update),
        QuitResponse::Defer
    );

    state.reading_pending_updates.clear();
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::Update))
    );
    assert_eq!(state.poll_pending_quit(), None);
    assert_eq!(
        request_quit(&mut state, QuitReason::Update),
        QuitResponse::Quit
    );
}

#[test]
fn acknowledged_write_allows_quit_even_if_the_worker_then_fails() {
    let mut state = pending_state(PersistenceState::Ready);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );

    state.reading_pending_updates.clear();
    state.persistence_state = PersistenceState::Unavailable;
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(state.poll_pending_quit(), None);
}

#[test]
fn pending_updates_are_preserved_when_session_end_cannot_wait() {
    let mut state = pending_state(PersistenceState::Unavailable);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );

    assert_eq!(
        request_quit(&mut state, QuitReason::SessionEnd),
        QuitResponse::Quit
    );
    assert_eq!(state.pending_quit, PendingQuitState::Idle);
    assert_eq!(state.reading_pending_updates.len(), 1);
}

#[test]
fn reading_actions_are_rejected_while_quit_waits_for_storage() {
    let mut state = pending_state(PersistenceState::Ready);
    assert_eq!(
        request_quit(&mut state, QuitReason::User),
        QuitResponse::Defer
    );

    assert!(!state.set_reading_status("second-article", ReadingStatus::Saved));
    assert_eq!(
        state.reading_status("second-article"),
        ReadingStatus::Unread
    );
    assert_eq!(state.reading_pending_updates.len(), 1);
}
