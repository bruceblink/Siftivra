use std::thread;
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{FeedStatus, HistorySearchResult};
use crate::state::{State, Workspace};

const SHARED_ARTICLE_ID: &str = "shared-reading-article";

fn item(title: &str) -> FeedItem {
    FeedItem::new(
        SHARED_ARTICLE_ID,
        title,
        "https://example.test/shared-reading-article",
        "2026-12-20T03:00:00Z",
        "hackernews",
    )
}

fn refresh_remote(state: &mut State, endpoint: &str, title: &str) {
    state.remote_base_url = TextEdit::new(endpoint);
    let article = item(title);
    state.begin_remote_refresh_with(move |_| Ok(vec![article]));
    for _ in 0..200 {
        if state.poll_remote() {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("remote Feed request did not settle");
}

#[test]
fn reading_state_is_isolated_between_remote_endpoints_and_restored_locally() {
    let mut state = State {
        feed_items: vec![item("Local article")],
        selected_item: Some(SHARED_ARTICLE_ID.to_owned()),
        ..State::default()
    };
    assert!(state.set_reading_status(SHARED_ARTICLE_ID, ReadingStatus::Saved));

    refresh_remote(
        &mut state,
        "https://first.example/",
        "First service article",
    );
    assert_eq!(state.feed_items[0].title, "First service article");
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Unread
    );
    assert_eq!(state.selected_item, None);
    assert!(state.set_reading_status(SHARED_ARTICLE_ID, ReadingStatus::Saved));
    state.selected_item = Some(SHARED_ARTICLE_ID.to_owned());
    state.feed_scroll_offset = 312.0;

    refresh_remote(
        &mut state,
        "https://second.example",
        "Second service article",
    );
    assert_eq!(state.feed_items[0].title, "Second service article");
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Unread
    );
    assert_eq!(state.selected_item, None);
    assert_eq!(state.feed_scroll_offset, 0.0);
    assert!(state.set_reading_status(SHARED_ARTICLE_ID, ReadingStatus::Hidden));

    refresh_remote(
        &mut state,
        "https://first.example",
        "First service article refreshed",
    );
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Saved
    );
    state.selected_item = Some(SHARED_ARTICLE_ID.to_owned());
    state.feed_scroll_offset = 312.0;
    refresh_remote(
        &mut state,
        "https://first.example/",
        "First service article again",
    );
    assert_eq!(state.selected_item.as_deref(), Some(SHARED_ARTICLE_ID));
    assert_eq!(state.feed_scroll_offset, 312.0);

    state.remote_base_url = TextEdit::new("https://second.example/");
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Saved
    );
    state.refresh_fixture();
    assert_eq!(state.status, FeedStatus::Refreshed);
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Saved
    );
}

#[test]
fn editing_or_failing_remote_scope_keeps_the_displayed_feed_scope() {
    let mut state = State::default();
    refresh_remote(&mut state, "https://first.example", "First service article");
    assert!(state.set_reading_status(SHARED_ARTICLE_ID, ReadingStatus::Saved));

    state.remote_base_url = TextEdit::new("https://second.example");
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Saved
    );

    state.begin_remote_refresh_with(|_| Err("mock service error".to_owned()));
    for _ in 0..200 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }

    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
    assert_eq!(state.feed_items[0].title, "First service article");
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Saved
    );
}

#[test]
fn successful_history_result_uses_the_same_reading_scope_as_its_feed_endpoint() {
    let endpoint = "https://same.example";
    let mut state = State {
        feed_items: vec![item("Local article")],
        workspace: Workspace::History,
        remote_base_url: TextEdit::new(endpoint),
        history_query: TextEdit::new("rust"),
        ..State::default()
    };
    assert!(state.set_reading_status(SHARED_ARTICLE_ID, ReadingStatus::Saved));
    state.apply_history_result(
        endpoint.to_owned(),
        "rust".to_owned(),
        Ok(HistorySearchResult::session_only(vec![item(
            "History article",
        )])),
    );
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
    assert_eq!(
        state.reading_status(SHARED_ARTICLE_ID),
        ReadingStatus::Unread
    );
    assert!(state.set_reading_status(SHARED_ARTICLE_ID, ReadingStatus::Read));

    state.workspace = Workspace::Feed;
    refresh_remote(&mut state, endpoint, "Feed article from same service");
    assert_eq!(state.reading_status(SHARED_ARTICLE_ID), ReadingStatus::Read);
}
