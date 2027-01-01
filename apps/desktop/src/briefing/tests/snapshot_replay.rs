use std::path::Path;
use std::sync::{Arc, mpsc};
use std::time::Duration;

use siftivra_core::briefing::FollowState;

use super::{BriefingState, Temp, stop, wait_for_profile};

// Produce two complete snapshots of one dataset from the fictional example.
// The second topic has its own source and does not make a numeric claim.
fn snapshots() -> (serde_json::Value, serde_json::Value) {
    let mut corrected: serde_json::Value =
        serde_json::from_slice(include_bytes!("../example.json")).unwrap();
    let mut source = corrected["sources"][0].clone();
    source["citation"]["url"] = "https://briefing.example/harbor/notice".into();
    source["source"] = "Fictional Harbor notice".into();
    source["excerpt"] = "Harbor opened a public reading room.".into();
    let mut event = corrected["events"][0].clone();
    let mut update = event["updates"][0].clone();
    update["node"] = 22.into();
    update["kind"] = "context".into();
    update["text"] = "Harbor opened a public reading room.".into();
    update["limitation"] = "Opening hours are unknown.".into();
    update["claim"] = serde_json::Value::Null;
    update["links"] = serde_json::json!([{ "role": "context", "citation": source["citation"] }]);
    event["id"] = 2.into();
    event["title"] = "Harbor reading room".into();
    event["topic"] = "Libraries".into();
    event["updates"] = serde_json::json!([update]);
    corrected["events"].as_array_mut().unwrap().push(event);
    corrected["sources"].as_array_mut().unwrap().push(source);

    let mut first = corrected.clone();
    first["as_of_ms"] = 1_798_761_599_999_u64.into();
    first["events"][0]["updates"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    first["records"].as_array_mut().unwrap().truncate(1);
    first["sources"].as_array_mut().unwrap().remove(1);
    (first, corrected)
}

fn start_and_import(path: &Path) -> (BriefingState, mpsc::Receiver<()>) {
    let (tx, rx) = mpsc::channel();
    let mut state = BriefingState::default();
    state.setup_worker(Arc::new(move || {
        let _ = tx.send(());
    }));
    import(&mut state, &rx, path);
    (state, rx)
}

fn import(state: &mut BriefingState, rx: &mpsc::Receiver<()>, path: &Path) {
    state.request_import(path.to_owned());
    wait_for_profile(state, rx);
    assert_eq!(
        state.import_notice.as_deref(),
        Some("Local snapshot opened")
    );
}

fn wait_for_save(state: &mut BriefingState, rx: &mpsc::Receiver<()>) {
    while state.has_pending_save() {
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        state.poll_worker();
    }
    assert!(!state.has_failed_save());
}

#[test]
fn local_reimport_keeps_correction_unseen_across_profile_restart() {
    let temp = Temp::new();
    let first_path = temp.file("first.json");
    let corrected_path = temp.file("corrected.json");
    let employment_profile = temp.file("employment.json");
    let library_profile = temp.file("libraries.json");
    let (first, corrected) = snapshots();
    std::fs::write(&first_path, serde_json::to_vec(&first).unwrap()).unwrap();
    std::fs::write(&corrected_path, serde_json::to_vec(&corrected).unwrap()).unwrap();

    let (mut state, rx) = start_and_import(&first_path);
    let public_first = state.overview();
    state.request_profile(employment_profile.clone(), true);
    wait_for_profile(&mut state, &rx);
    state.follow(1);
    state.select_event(1);
    let old = state.selected_detail().unwrap().card.update.key;
    state.acknowledge(old);
    wait_for_save(&mut state, &rx);
    assert_eq!(state.following()[0].unseen, 0);
    assert_eq!(state.overview(), public_first);

    import(&mut state, &rx, &corrected_path);
    state.select_event(1);
    let detail = state.selected_detail().unwrap();
    let correction = detail.card.update.key;
    assert_ne!(correction, old);
    assert!(!detail.card.update.seen);
    assert!(detail.timeline.iter().any(|u| u.key == old && u.seen));
    assert_eq!(state.following()[0].unseen, 1);
    let public_corrected = state.overview();
    import(&mut state, &rx, &corrected_path);
    assert_eq!(state.following()[0].unseen, 1);
    assert_eq!(state.following()[0].update.key, correction);
    assert_eq!(state.overview(), public_corrected);
    stop(&mut state);

    let (mut restored, rx) = start_and_import(&corrected_path);
    restored.request_profile(employment_profile, false);
    wait_for_profile(&mut restored, &rx);
    assert_eq!(restored.follow_state(1), Some(FollowState::Active));
    assert_eq!(restored.following()[0].unseen, 1);
    restored.select_event(1);
    let detail = restored.selected_detail().unwrap();
    assert!(!detail.card.update.seen);
    assert!(detail.timeline.iter().any(|u| u.key == old && u.seen));
    assert_eq!(restored.overview(), public_corrected);
    let citation = detail
        .card
        .update
        .evidence
        .iter()
        .find(|e| e.citation.version == 2)
        .unwrap()
        .citation
        .clone();
    restored.show_evidence(citation);
    assert!(
        restored
            .selected_evidence()
            .unwrap()
            .excerpt
            .contains("800")
    );
    stop(&mut restored);

    let (mut other, rx) = start_and_import(&corrected_path);
    other.request_profile(library_profile, true);
    wait_for_profile(&mut other, &rx);
    other.follow(2);
    wait_for_save(&mut other, &rx);
    assert_eq!(other.follow_state(1), None);
    assert_eq!(other.following()[0].id, 2);
    assert_eq!(other.overview(), public_corrected);
    stop(&mut other);
}

#[test]
fn conflicting_reimport_does_not_reuse_reviewed_update_identity() {
    let temp = Temp::new();
    let first_path = temp.file("first.json");
    let conflict_path = temp.file("conflict.json");
    let corrected_path = temp.file("corrected.json");
    let (first, corrected) = snapshots();
    let mut conflict = first.clone();
    conflict["events"][0]["updates"][0]["text"] = "A different statement.".into();
    for (path, snapshot) in [
        (&first_path, &first),
        (&conflict_path, &conflict),
        (&corrected_path, &corrected),
    ] {
        std::fs::write(path, serde_json::to_vec(snapshot).unwrap()).unwrap();
    }
    let (mut state, rx) = start_and_import(&first_path);
    state.follow(1);
    state.select_event(1);
    let original = state.selected_detail().unwrap().card.update;
    state.acknowledge(original.key);
    let overview = state.overview();

    state.request_import(conflict_path);
    wait_for_profile(&mut state, &rx);
    assert!(
        state
            .import_notice
            .as_deref()
            .unwrap()
            .contains("Import failed")
    );
    assert_eq!(state.overview(), overview);
    let retained = state.selected_detail().unwrap().card.update;
    assert_eq!(retained.key, original.key);
    assert_eq!(retained.text, original.text);
    assert!(retained.seen);
    assert_eq!(state.following()[0].unseen, 0);

    import(&mut state, &rx, &corrected_path);
    state.select_event(1);
    assert_eq!(state.following()[0].unseen, 1);
    assert!(!state.selected_detail().unwrap().card.update.seen);
    stop(&mut state);
}
