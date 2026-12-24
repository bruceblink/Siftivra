use super::*;

#[test]
fn older_pending_revision_does_not_hide_a_higher_main_state() {
    let database = TempDatabase::new();
    let stale_profile = pending_unread_after_saved_revision(&database);
    set_main_state(&database, ReadingStatus::Read, 82);
    set_main_state(&database, ReadingStatus::Hidden, 83);
    install_stale_sidecar(&database, &stale_profile);

    let persistence =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("attach pair with a higher main revision");
    let hydration = persistence
        .hydrate_with_pending(&reading_scope("desktop"))
        .expect("ignore the older pending revision");
    assert!(hydration.records.iter().any(|(_, key, status)| {
        key == "tombstone-article" && *status == ReadingStatus::Hidden
    }));
}
