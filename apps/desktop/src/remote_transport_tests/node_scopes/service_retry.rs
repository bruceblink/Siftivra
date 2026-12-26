use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use rune::TextEdit;

use super::{Mock, State, settle};
use crate::feed::FeedStatus;

#[test]
fn throttled_feed_and_discovery_wait_per_service_and_retry_the_selected_source() {
    for (mode, discover) in [(100, false), (101, true)] {
        let first = Mock::start();
        let second = Mock::start();
        let mut state = State {
            remote_base_url: TextEdit::new(first.url.clone()),
            ..State::default()
        };
        state.begin_source_discovery();
        settle(&mut state);
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        state.select_source("source-a");
        let items = state.feed_items.clone();
        let sources = state.source_options.clone();
        let catalog = state.displayed_source_catalog.clone();
        assert!(!items.is_empty());
        first.paths();

        first.mode.store(mode, Ordering::Release);
        if discover {
            state.begin_source_discovery();
        } else {
            state.begin_remote_refresh();
        }
        settle(&mut state);
        let paths = first.paths();
        if discover {
            assert_eq!(paths, ["/api/v1/node"]);
            assert!(matches!(state.status, FeedStatus::RemoteSourcesError(_)));
        } else {
            assert_eq!(paths, ["/api/v1/node", "/api/v1/sources/batch:source-a"]);
            assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        }
        let retry_at = Instant::now() + Duration::from_millis(1100);
        first.mode.store(0, Ordering::Release);
        state.begin_remote_refresh();
        settle(&mut state);
        assert!(
            first.paths().is_empty(),
            "a throttled service must receive no requests"
        );
        assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        let notice = state.status.label();
        assert!(notice.to_lowercase().contains("retry after"), "{notice}");
        assert!(!notice.contains("unavailable"), "{notice}");
        assert_eq!(state.feed_items, items);
        assert_eq!(state.source_options, sources);
        assert_eq!(state.displayed_source_catalog, catalog);
        assert_eq!(state.selected_source, "source-a");

        state.begin_source_discovery();
        settle(&mut state);
        assert!(
            first.paths().is_empty(),
            "discovery must share the service delay"
        );
        assert!(matches!(state.status, FeedStatus::RemoteSourcesError(_)));
        assert_eq!(state.feed_items, items);
        assert_eq!(state.source_options, sources);

        state.remote_base_url = TextEdit::new(second.url.clone());
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        assert_eq!(
            second.paths(),
            [
                "/api/v1/node",
                "/api/v1/sources",
                "/api/v1/sources/batch:source-a"
            ]
        );
        assert!(first.paths().is_empty());

        // Wait for the one-second server delay measured after the failed response.
        if let Some(remaining) = retry_at.checked_duration_since(Instant::now()) {
            thread::sleep(remaining);
        }
        state.remote_base_url = TextEdit::new(format!("{}/", first.url));
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        first.paths();
        state.select_source("source-a");
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        assert_eq!(
            first.paths(),
            ["/api/v1/node", "/api/v1/sources/batch:source-a"]
        );
    }
}

#[test]
fn invalid_and_duplicate_retry_headers_do_not_block_a_new_request() {
    for mode in [102, 103] {
        let mock = Mock::start();
        let mut state = State {
            remote_base_url: TextEdit::new(mock.url.clone()),
            ..State::default()
        };
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        let previous = state.feed_items.clone();
        mock.paths();
        mock.mode.store(mode, Ordering::Release);
        state.begin_remote_refresh();
        settle(&mut state);
        assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        assert_eq!(state.feed_items, previous);
        mock.paths();
        mock.mode.store(0, Ordering::Release);
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(state.status, FeedStatus::RemoteRefreshed);
        assert!(mock.paths().contains(&"/api/v1/node".to_owned()));
    }
}
