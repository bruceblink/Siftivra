use siftivra_core::briefing::CoverageState;

use super::input;

#[test]
fn stale_snapshot_import_preserves_recorded_coverage_without_inferring_connectivity() {
    let mut json: serde_json::Value =
        serde_json::from_slice(include_bytes!("../example.json")).unwrap();
    let coverage = &mut json["coverage"][0];
    coverage["state"] = "stale".into();
    coverage["last_success_ms"] = 1_798_700_000_000_u64.into();
    let loaded = input::decode(&serde_json::to_vec(&json).unwrap()).unwrap();
    let view = loaded
        .snapshot
        .overview(loaded.as_of_ms, 5)
        .coverage
        .unwrap();
    assert_eq!(view.state, CoverageState::Stale);
    assert_eq!(view.last_success_ms, Some(1_798_700_000_000));
    assert_eq!(view.sources_succeeded, 1);
    assert_eq!(view.sources_failed, 1);

    json["coverage"][0]["last_success_ms"] = serde_json::Value::Null;
    let loaded = input::decode(&serde_json::to_vec(&json).unwrap()).unwrap();
    let view = loaded
        .snapshot
        .overview(loaded.as_of_ms, 5)
        .coverage
        .unwrap();
    assert_eq!(view.state, CoverageState::Stale);
    assert_eq!(view.last_success_ms, None);

    json["coverage"][0]["last_success_ms"] = 1_798_761_600_001_u64.into();
    assert!(input::decode(&serde_json::to_vec(&json).unwrap()).is_err());
}
