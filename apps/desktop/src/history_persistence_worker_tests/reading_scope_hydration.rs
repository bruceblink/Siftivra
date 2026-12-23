use super::*;

#[test]
fn explicit_setup_hydrates_history_without_using_the_ui_thread_for_storage() {
    let database = TempDatabase::new();
    let payload = payload_with_event_id();
    {
        let mut persistence = HistoryPersistence::open(&database.path).expect("open storage");
        persistence
            .save(
                "https://fixture.test",
                &request("rust"),
                1_780_000_000_000,
                &payload,
            )
            .expect("save history snapshot");
    }
    let mut state = State {
        workspace: Workspace::History,
        status: FeedStatus::HistoryLoading,
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };
    assert!(state.set_reading_status("history-1", ReadingStatus::Saved));
    state.setup_history_persistence(database.path.clone(), notify());
    for _ in 0..200 {
        state.poll_history_persistence();
        if state.feed_items.iter().any(|item| item.id == "history-1") {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }

    assert_eq!(state.status, FeedStatus::HistoryLoading);
    assert_eq!(state.feed_items[0].id, "history-1");
    let mut expected_scope_state = State::default();
    expected_scope_state.use_endpoint_reading_scope("https://fixture.test");
    assert_eq!(state.reading_scope, expected_scope_state.reading_scope);
    assert_eq!(state.reading_status("history-1"), ReadingStatus::Unread);
    assert_eq!(
        state.history_event_ids.get("history-1").map(String::as_str),
        Some("event-1")
    );
}
