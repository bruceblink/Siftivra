use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use siftivra_core::briefing::{FollowState, Reader, UpdateKey};

use super::{BriefingDay, BriefingState, input, profile};

mod coverage_replay;
mod navigation_tests;
mod snapshot_replay;

struct Temp(PathBuf);

impl Temp {
    fn new() -> Self {
        let path =
            std::env::temp_dir().join(format!("siftivra-briefing-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn example_replays_correction_without_implicitly_marking_it_seen() {
    let mut state = BriefingState::default();
    state.set_day(BriefingDay::Yesterday);
    state.select_event(1);
    let old = state.selected_detail().unwrap().card.update.key;
    state.follow(1);
    state.acknowledge(old);
    assert!(state.selected_detail().unwrap().card.update.seen);
    state.set_day(BriefingDay::Today);
    let overview = state.overview();
    let correction = overview.corrections.first().unwrap();
    assert_eq!(correction.id, 1);
    assert_ne!(correction.update.key, old);
    state.select_update(correction.update.key);
    assert!(!state.selected_detail().unwrap().card.update.seen);
    assert_eq!(state.following()[0].unseen, 1);
    assert!(state.overview().trends.iter().any(|c| c.id == 4));
    let detail = state
        .loaded
        .snapshot
        .detail(4, &state.reader, state.as_of_ms())
        .unwrap();
    assert!(detail.series[0].points.iter().any(|p| p.value.is_none()));
    assert!(
        detail.series[0]
            .points
            .iter()
            .any(|p| p.value.as_ref().is_some_and(|v| v.denominator == Some(100)))
    );
    state.acknowledge(UpdateKey {
        event: 1,
        node: 11,
        version: 999,
    });
    assert_eq!(state.following()[0].unseen, 1);
}

#[test]
fn example_plan_comparison_uses_current_revisions_and_denominators() {
    use siftivra_core::briefing::EvidenceRole;
    let mut state = BriefingState::default();
    state.set_day(BriefingDay::Yesterday);
    state.select_event(1);
    let previous = state.selected_detail().unwrap();
    assert_eq!(
        previous.series[0].points[0]
            .value
            .as_ref()
            .unwrap()
            .numerator,
        1000
    );
    assert!(!previous.card.update.text.contains("1,200"));
    state.set_day(BriefingDay::Today);
    state.select_event(1);
    let north = state.selected_detail().unwrap();
    state.select_event(2);
    let harbor = state.selected_detail().unwrap();
    let n = north.series[0].points[0].value.as_ref().unwrap();
    let h = harbor.series[0].points[0].value.as_ref().unwrap();
    assert_eq!(n.numerator + h.numerator, 1200);
    assert_eq!(n.numerator * 100 / n.denominator.unwrap(), 1);
    assert_eq!(h.numerator * 100 / h.denominator.unwrap(), 20);
    assert_eq!(
        north.series[0].history[0].value.as_ref().unwrap().numerator,
        1000
    );
    assert!(north.card.update.text.contains("1,200"));
    assert!(
        north
            .card
            .update
            .evidence
            .iter()
            .any(|e| e.role == EvidenceRole::Context && e.source.contains("Harbor"))
    );
}

#[test]
fn json_template_validates_and_rejects_unknown_or_damaged_input() {
    let bytes = include_bytes!("example.json");
    assert!(input::decode(bytes).is_ok());
    let mut json: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    json["schema_version"] = 2.into();
    assert!(input::decode(&serde_json::to_vec(&json).unwrap()).is_err());
    json["schema_version"] = 1.into();
    json["dataset"] = "rss.fake".into();
    assert!(input::decode(&serde_json::to_vec(&json).unwrap()).is_err());
    json["dataset"] = "test".into();
    json["sources"] = serde_json::json!([]);
    assert!(input::decode(&serde_json::to_vec(&json).unwrap()).is_err());
    assert!(input::decode(b"{broken").is_err());
}

#[test]
fn profile_is_scoped_locked_and_reopens_without_content() {
    let temp = Temp::new();
    let path = temp.file("profile.json");
    let (mut store, initial) = profile::Store::open(&path, "local:test").unwrap();
    assert!(initial.is_none());
    assert!(profile::Store::open(&path, "local:test").is_err());
    let mut reader = Reader::default();
    assert!(reader.follow(1));
    assert!(reader.pause(1));
    store.save(&reader.state()).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let text = String::from_utf8(bytes).unwrap();
    assert!(!text.contains("http"));
    assert!(!text.contains("Northline"));
    drop(store);
    assert!(profile::Store::open(&path, "local:other").is_err());
    let (_, restored) = profile::Store::open(&path, "local:test").unwrap();
    assert_eq!(
        restored.unwrap().state().follows.get(&1),
        Some(&FollowState::Paused)
    );
}

#[test]
fn profile_preserves_corrupt_and_externally_changed_files() {
    let temp = Temp::new();
    let path = temp.file("profile.json");
    let (mut store, _) = profile::Store::open(&path, "local:test").unwrap();
    store.save(&Reader::default().state()).unwrap();
    std::fs::write(&path, b"corrupt").unwrap();
    assert!(store.save(&Reader::default().state()).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"corrupt");
    drop(store);
    assert!(profile::Store::open(&path, "local:test").is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"corrupt");
}

fn start_profile(path: &Path) -> (BriefingState, mpsc::Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let mut state = BriefingState {
        profile_path: Some(path.to_owned()),
        profile_ready: false,
        ..BriefingState::default()
    };
    state.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    while !state.profile_ready {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.poll_worker();
    }
    (state, rx)
}

fn stop(state: &mut BriefingState) {
    let watch = state.worker.take().unwrap().shutdown_watch();
    assert!(crate::persistence_lifecycle::wait_for_joins(
        &[watch],
        Instant::now() + Duration::from_secs(3)
    ));
}

#[test]
fn worker_restart_restores_only_scoped_choices_and_exact_seen_versions() {
    let temp = Temp::new();
    let path = temp.file("profile.json");
    let (mut state, rx) = start_profile(&path);
    state.set_day(BriefingDay::Yesterday);
    let old = state.selected_detail().unwrap().card.update.key;
    state.follow(old.event);
    state.acknowledge(old);
    while state.persistence_label.contains("saving") {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.poll_worker();
    }
    assert_eq!(state.persistence_label, "Local profile · saved");
    stop(&mut state);
    let (mut restored, _) = start_profile(&path);
    assert_eq!(restored.follow_state(old.event), Some(FollowState::Active));
    restored.set_day(BriefingDay::Yesterday);
    restored.select_event(old.event);
    assert!(restored.selected_detail().unwrap().card.update.seen);
    restored.set_day(BriefingDay::Today);
    restored.select_event(old.event);
    assert!(!restored.selected_detail().unwrap().card.update.seen);
    stop(&mut restored);
}

#[test]
fn import_failure_keeps_current_snapshot_and_scope_switch_clears_reader() {
    let temp = Temp::new();
    let (tx, rx) = mpsc::channel();
    let mut state = BriefingState::default();
    state.follow(1);
    state.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_import(temp.file("missing.json"));
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    state.poll_worker();
    assert!(state.import_notice.as_deref().unwrap().contains("failed"));
    assert_eq!(state.follow_state(1), Some(FollowState::Active));
    let path = temp.file("snapshot.json");
    std::fs::write(&path, include_bytes!("example.json")).unwrap();
    state.request_import(path);
    rx.recv_timeout(Duration::from_secs(3)).unwrap();
    state.poll_worker();
    assert!(!state.is_example);
    assert_eq!(state.follow_state(1), None);
    stop(&mut state);
}

fn wait_for_profile(state: &mut BriefingState, rx: &mpsc::Receiver<()>) {
    while state.profile_busy() {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.poll_worker();
    }
}

#[test]
fn explicit_profile_create_open_and_failed_create_never_replace_existing_data() {
    let temp = Temp::new();
    let path = temp.file("progress.json");
    let (tx, rx) = mpsc::channel();
    let mut state = BriefingState::default();
    state.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.follow(1);
    state.request_profile(path.clone(), true);
    assert!(state.has_pending_save());
    wait_for_profile(&mut state, &rx);
    assert!(state.profile_active());
    assert!(!state.has_pending_save());
    stop(&mut state);
    let saved = std::fs::read(&path).unwrap();

    let (tx, rx) = mpsc::channel();
    let mut state = BriefingState::default();
    state.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_profile(path.clone(), true);
    wait_for_profile(&mut state, &rx);
    assert!(state.has_failed_save());
    assert_eq!(std::fs::read(&path).unwrap(), saved);
    state.keep_session_only();
    assert!(!state.has_failed_save());
    state.request_profile(path.clone(), false);
    wait_for_profile(&mut state, &rx);
    assert!(state.profile_active());
    assert_eq!(state.follow_state(1), Some(FollowState::Active));
    stop(&mut state);
}

#[test]
fn opening_progress_does_not_replace_session_choices_or_foreign_scope() {
    let temp = Temp::new();
    let path = temp.file("foreign.json");
    let (mut store, _) = profile::Store::open(&path, "local:another-dataset").unwrap();
    store.save(&Reader::default().state()).unwrap();
    drop(store);
    let before = std::fs::read(&path).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut state = BriefingState::default();
    state.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_profile(path.clone(), false);
    wait_for_profile(&mut state, &rx);
    assert!(!state.profile_active());
    assert_eq!(std::fs::read(&path).unwrap(), before);
    state.follow(1);
    state.request_profile(path, false);
    assert_eq!(state.follow_state(1), Some(FollowState::Active));
    assert!(
        state
            .profile_notice
            .as_deref()
            .unwrap()
            .contains("fresh session")
    );
    stop(&mut state);
}

#[test]
fn filters_do_not_change_public_results_or_retain_hidden_selection() {
    use siftivra_core::briefing::BriefingFilter;
    let mut state = BriefingState::default();
    state.follow(1);
    let public = state.overview();
    state.set_personalization(false);
    assert_eq!(state.overview(), public);
    state.set_filter(BriefingFilter {
        region: Some("Eastport".into()),
        ..Default::default()
    });
    assert_eq!(state.selected_event, Some(3));
    assert!(
        state
            .overview()
            .changes
            .iter()
            .all(|c| c.region == "Eastport")
    );
    state.set_filter(BriefingFilter {
        topic: Some("missing".into()),
        ..Default::default()
    });
    assert_eq!(state.selected_event, None);
}

#[test]
fn reviewed_and_following_pages_reset_and_clamp_when_state_changes() {
    use siftivra_core::briefing::BriefingFilter;
    let mut json: serde_json::Value =
        serde_json::from_slice(include_bytes!("example.json")).unwrap();
    let template = json["events"][0].clone();
    let events: Vec<_> = (1..=53)
        .map(|id| {
            let mut event = template.clone();
            event["id"] = id.into();
            event["title"] = format!("Synthetic event {id}").into();
            event
        })
        .collect();
    json["events"] = events.into();
    let loaded = input::decode(&serde_json::to_vec(&json).unwrap()).unwrap();
    let mut state = BriefingState::new(loaded);
    assert_eq!(state.reviewed_page().pages, 3);
    state.reviewed_next();
    state.reviewed_next();
    state.reviewed_next();
    assert_eq!(state.reviewed_page().page, 2);
    assert_eq!(state.reviewed_page().overview.corrections.len(), 13);
    for id in 1..=53 {
        state.follow(id);
    }
    state.mode = super::BriefingMode::Following;
    state.reset_reviewed_page();
    state.reviewed_next();
    assert_eq!(state.following_page().page, 1);
    state.set_filter(BriefingFilter {
        region: Some("missing".into()),
        ..Default::default()
    });
    assert_eq!(
        (state.following_page().page, state.following_page().pages),
        (0, 1)
    );
    assert!(state.following_page().cards.is_empty());
}

#[test]
fn quit_waits_for_profile_creation_and_requires_a_decision_on_failure() {
    use crate::state::{PendingQuitAction, PendingQuitState, State, on_quit_request_with_reason};
    use rune::{QuitReason, QuitResponse, Tx};
    let temp = Temp::new();
    let path = temp.file("progress.json");
    let (tx, rx) = mpsc::channel();
    let mut state = State::default();
    state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.briefing.follow(1);
    state.request_briefing_profile(path.clone(), true);
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    wait_for_profile(&mut state.briefing, &rx);
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Quit
    );
    stop(&mut state.briefing);

    let (tx, rx) = mpsc::channel();
    let mut state = State::default();
    state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_briefing_profile(path, true);
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    wait_for_profile(&mut state.briefing, &rx);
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
    stop(&mut state.briefing);
}

#[test]
fn quit_waits_for_progress_updates_and_preserves_externally_changed_file() {
    use crate::state::{PendingQuitAction, PendingQuitState, State, on_quit_request_with_reason};
    use rune::{QuitReason, QuitResponse, Tx};
    let temp = Temp::new();
    let path = temp.file("progress.json");
    let (tx, rx) = mpsc::channel();
    let mut state = State::default();
    state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_briefing_profile(path.clone(), true);
    wait_for_profile(&mut state.briefing, &rx);
    state.briefing_follow(1);
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    while state.briefing.has_pending_save() {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.briefing.poll_worker();
    }
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Quit
    );
    stop(&mut state.briefing);

    let (tx, rx) = mpsc::channel();
    let mut state = State::default();
    state.briefing.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    state.request_briefing_profile(path.clone(), false);
    wait_for_profile(&mut state.briefing, &rx);
    std::fs::write(&path, b"external change").unwrap();
    state.briefing_pause(1);
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    while state.briefing.has_pending_save() {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.briefing.poll_worker();
    }
    assert!(state.briefing.has_failed_save());
    assert_eq!(state.poll_pending_quit(), None);
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::DecisionRequired { .. }
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"external change");
    assert!(state.discard_unsaved_reading_changes_and_quit());
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    stop(&mut state.briefing);
}
