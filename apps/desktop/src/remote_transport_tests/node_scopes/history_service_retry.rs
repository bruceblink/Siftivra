use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use rune::TextEdit;

use super::{Mock, State, settle};
use crate::feed::FeedStatus;
use crate::state::Workspace;

#[test]
fn history_throttle_is_shared_with_feed_and_discovery_per_service() {
    for mode in [104, 106] {
        let first = Mock::start();
        let second = Mock::start();
        let mut state = State {
            remote_base_url: TextEdit::new(first.url.clone()),
            ..State::default()
        };
        state.set_workspace(Workspace::History);
        state.begin_history_refresh("rust");
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::HistoryRefreshed);
        let previous = state.feed_items.clone();
        assert!(!previous.is_empty());
        first.paths();

        first.mode.store(mode, Ordering::Release);
        state.begin_history_refresh("rust");
        settle(&mut state);
        let retry_at = Instant::now() + Duration::from_millis(1100);
        let paths = first.paths();
        assert_eq!(paths.len(), if mode == 104 { 2 } else { 1 });
        assert_eq!(paths[0], "/api/v1/node");
        assert!(matches!(state.status, FeedStatus::HistoryError(_)));
        assert_eq!(state.feed_items, previous);
        first.mode.store(0, Ordering::Release);

        state.begin_history_refresh("rust");
        settle(&mut state);
        assert!(first.paths().is_empty());
        let notice = state.status.label();
        assert!(notice.to_lowercase().contains("retry after"), "{notice}");
        assert_eq!(state.feed_items, previous);

        state.begin_source_discovery();
        settle(&mut state);
        assert!(first.paths().is_empty());
        state.begin_remote_refresh();
        settle(&mut state);
        assert!(first.paths().is_empty());

        state.remote_base_url = TextEdit::new(second.url.clone());
        state.set_workspace(Workspace::History);
        state.begin_history_refresh("rust");
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::HistoryRefreshed);
        assert_eq!(second.paths(), ["/api/v1/node", "/api/v1/articles/search"]);
        assert!(first.paths().is_empty());

        if let Some(remaining) = retry_at.checked_duration_since(Instant::now()) {
            thread::sleep(remaining);
        }
        state.remote_base_url = TextEdit::new(format!("{}/", first.url));
        state.begin_history_refresh("rust");
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::HistoryRefreshed);
        assert_eq!(first.paths(), ["/api/v1/node", "/api/v1/articles/search"]);
    }
}

#[test]
fn throttled_event_preserves_rows_and_retries_the_same_cursor() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.set_workspace(Workspace::History);
    state.begin_history_refresh("rust");
    settle(&mut state);
    state.begin_history_event_refresh("shared-article");
    settle(&mut state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    let rows = state.history_event_items.clone();
    assert!(!rows.is_empty());
    mock.paths();

    mock.mode.store(105, Ordering::Release);
    state.load_next_history_event();
    settle(&mut state);
    let retry_at = Instant::now() + Duration::from_millis(1100);
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/events/event-1"]);
    assert!(matches!(state.status, FeedStatus::HistoryEventError(_)));
    assert_eq!(state.history_event_items, rows);

    mock.mode.store(0, Ordering::Release);
    state.load_next_history_event();
    settle(&mut state);
    assert!(mock.paths().is_empty());
    let notice = state.status.label();
    assert!(notice.to_lowercase().contains("retry after"), "{notice}");
    assert_eq!(state.history_event_items, rows);

    state.begin_history_refresh("rust");
    settle(&mut state);
    assert!(mock.paths().is_empty(), "search must share the event delay");
    assert!(state.status.label().to_lowercase().contains("retry after"));
    assert_eq!(state.history_event_items, rows);

    if let Some(remaining) = retry_at.checked_duration_since(Instant::now()) {
        thread::sleep(remaining);
    }
    state.load_next_history_event();
    settle(&mut state);
    assert!(mock.requests.lock().unwrap().iter().any(|request| {
        request.path.contains("/api/v1/events/event-1?")
            && request.path.contains("after=event-row-1")
    }));
    assert_eq!(mock.paths(), ["/api/v1/node", "/api/v1/events/event-1"]);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
    assert_eq!(&state.history_event_items[..rows.len()], rows.as_slice());
    assert_eq!(state.history_event_items.len(), rows.len() + 1);
    assert_eq!(state.history_event_items.last().unwrap().id, "event-row-2");
    assert!(state.history_event_complete());
}
