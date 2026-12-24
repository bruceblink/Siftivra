use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use rune::TextEdit;

use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

use super::{event_tests::event_response, test_node, wait_for_poll};

#[test]
fn cancelled_event_page_can_be_retried_after_a_failed_search() {
    let endpoint = "https://fixture.test";
    let mut state = State {
        workspace: Workspace::History,
        remote_base_url: TextEdit::new(endpoint),
        history_results_base_url: Some(endpoint.into()),
        history_results_node: Some(test_node(endpoint)),
        ..State::default()
    };
    state
        .history_event_ids
        .insert("article".into(), "event".into());
    state.begin_history_event_refresh_with("article", |_| {
        Ok(event_response(
            "event",
            Some("canonical"),
            1_780_000_000_000,
            &["event-01"],
            Some("event-01"),
        ))
    });
    wait_for_poll(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    let previous = state.history_event_items().to_vec();

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    state.load_next_history_event_with(move |request| {
        assert_eq!(request.after.as_deref(), Some("event-01"));
        started_tx.send(()).unwrap();
        release_rx.recv_timeout(Duration::from_secs(4)).unwrap();
        Err("obsolete event response".into())
    });
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    state.begin_history_refresh_with("rust", |_, _| Err("search failed".into()));
    wait_for_poll(&mut state);
    assert!(matches!(state.status, FeedStatus::HistoryError(_)));
    assert_eq!(state.history_event_items(), previous);
    release_tx.send(()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while state.active_remote_worker_count() != 0 {
        state.poll_remote();
        assert!(
            Instant::now() < deadline,
            "cancelled event worker did not exit"
        );
        thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(state.history_event_items(), previous);

    state.load_next_history_event_with(|request| {
        assert_eq!(request.after.as_deref(), Some("event-01"));
        Ok(event_response(
            "event",
            Some("canonical"),
            1_780_000_000_000,
            &["event-02"],
            None,
        ))
    });
    wait_for_poll(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(state.history_event_items().len(), 2);
    assert_eq!(state.history_event_items()[1].id, "event-02");
}
