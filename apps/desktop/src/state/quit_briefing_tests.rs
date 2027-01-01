use std::path::PathBuf;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use rune::{QuitReason, QuitResponse, Tx};
use siftivra_core::reading::ReadingStatus;

use super::{
    PendingQuitAction, PendingQuitState, PersistenceState, State, on_quit_request_with_reason,
};

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("siftivra-quit-briefing-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn profile(&self) -> PathBuf {
        self.0.join("progress.json")
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start_profile(path: PathBuf) -> (State, mpsc::Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let mut state = State::default();
    state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_briefing_profile(path, true);
    while state.briefing.profile_busy() {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.briefing.poll_worker();
    }
    assert!(state.briefing.profile_active());
    (state, rx)
}

fn queue_reading_and_briefing(state: &mut State, rx: &mpsc::Receiver<()>) {
    state.persistence_state = PersistenceState::Unavailable;
    state.persistence_path = Some("unused-reading-test.sqlite".into());
    assert!(state.set_reading_status("pending-article", ReadingStatus::Saved));
    assert_eq!(state.reading_pending_updates.len(), 1);
    state.briefing_follow(1);
    // The worker has produced its result, but the UI has not accepted it.
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert!(state.briefing.has_pending_save());
}

fn quit(state: &mut State) -> QuitResponse {
    on_quit_request_with_reason(state, QuitReason::User, &mut Tx::default())
}

fn stop(state: &mut State) {
    let watch = state.briefing.worker.take().unwrap().shutdown_watch();
    assert!(crate::persistence_lifecycle::wait_for_joins(
        &[watch],
        Instant::now() + Duration::from_secs(3)
    ));
}

#[test]
fn failed_reading_store_waits_for_briefing_success_before_discard_decision() {
    let temp = Temp::new();
    let (mut state, rx) = start_profile(temp.profile());
    queue_reading_and_briefing(&mut state, &rx);
    assert_eq!(quit(&mut state), QuitResponse::Defer);
    let deadline = state.pending_quit_deadline;
    assert_eq!(quit(&mut state), QuitResponse::Defer);
    assert_eq!(state.pending_quit_deadline, deadline);
    assert_eq!(state.poll_pending_quit(), None);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::Saving { .. }
    ));
    assert!(!state.discard_unsaved_reading_changes_and_quit());
    assert!(state.briefing.poll_worker());
    assert!(!state.briefing.has_pending_save());
    assert!(!state.briefing.has_failed_save());
    assert_eq!(state.poll_pending_quit(), None);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::DecisionRequired { .. }
    ));
    assert!(state.discard_unsaved_reading_changes_and_quit());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(temp.profile()).unwrap()).unwrap();
    assert_eq!(saved["follows"][0]["event"], 1);
    stop(&mut state);
}

#[test]
fn failed_briefing_write_requires_a_decision_without_overwriting_external_data() {
    let temp = Temp::new();
    let (mut state, rx) = start_profile(temp.profile());
    std::fs::write(temp.profile(), b"external content").unwrap();
    queue_reading_and_briefing(&mut state, &rx);
    assert_eq!(quit(&mut state), QuitResponse::Defer);
    assert_eq!(state.poll_pending_quit(), None);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::Saving { .. }
    ));
    assert!(state.briefing.poll_worker());
    assert!(state.briefing.has_failed_save());
    assert_eq!(state.poll_pending_quit(), None);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::DecisionRequired { .. }
    ));
    assert!(state.discard_unsaved_reading_changes_and_quit());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(std::fs::read(temp.profile()).unwrap(), b"external content");
    stop(&mut state);
}

#[test]
fn timeout_remains_an_explicit_choice_without_extending_the_deadline() {
    let temp = Temp::new();
    let (mut state, rx) = start_profile(temp.profile());
    queue_reading_and_briefing(&mut state, &rx);
    assert_eq!(quit(&mut state), QuitResponse::Defer);
    let deadline = Instant::now();
    state.pending_quit_deadline = Some(deadline);
    assert_eq!(quit(&mut state), QuitResponse::Defer);
    assert_eq!(state.pending_quit_deadline, Some(deadline));
    assert_eq!(state.poll_pending_quit(), None);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::AdmissionTimedOut { .. }
    ));
    assert!(!state.discard_unsaved_reading_changes_and_quit());
    assert!(state.quit_after_admission_timeout());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    stop(&mut state);
}

#[test]
fn unknown_reading_decision_cannot_discard_a_pending_briefing_in_any_store_state() {
    let temp = Temp::new();
    let (mut state, rx) = start_profile(temp.profile());
    queue_reading_and_briefing(&mut state, &rx);
    state
        .reading_unknown_operation_ids
        .insert("synthetic-unknown".into());
    assert_eq!(quit(&mut state), QuitResponse::Defer);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::DecisionRequired { .. }
    ));
    for persistence in [
        PersistenceState::Unavailable,
        PersistenceState::SessionOnly,
        PersistenceState::Ready,
        PersistenceState::Starting,
        PersistenceState::OutboxOnly,
    ] {
        state.persistence_state = persistence;
        assert!(!state.discard_unsaved_reading_changes_and_quit());
        assert!(!state.quit_with_unresolved_reading_state());
        assert!(state.briefing.has_pending_save());
    }
    assert!(state.briefing.poll_worker());
    assert!(state.quit_with_unresolved_reading_state());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    stop(&mut state);
}
