use super::*;

#[test]
fn failed_and_partial_new_node_refreshes_keep_the_old_feed_and_retry_the_new_node() {
    let mock = Mock::start();
    let mut state = State {
        remote_base_url: TextEdit::new(mock.url.clone()),
        ..State::default()
    };
    state.begin_source_discovery();
    settle(&mut state);
    state.begin_remote_refresh();
    settle(&mut state);
    state.select_source("source-a");
    let previous = state.feed_items.clone();
    assert!(!previous.is_empty());
    mock.paths();

    for mode in [7, 8] {
        mock.mode.store(mode, Ordering::Release);
        state.begin_remote_refresh();
        settle(&mut state);
        assert_eq!(
            mock.paths(),
            [
                "/api/v1/node",
                "/api/v1/sources",
                "/api/v1/sources/batch:source-b"
            ]
        );
        assert!(matches!(
            (&state.status, mode),
            (FeedStatus::RemoteError(_), 7) | (FeedStatus::RemoteDegraded(_), 8)
        ));
        assert_eq!(state.feed_items, previous);
        assert_eq!(state.reading_scope, scope(&mock.url, "node-a"));
        assert_eq!(
            crate::ui::filtered_items_for_state(&state).len(),
            previous.len()
        );
    }

    mock.mode.store(1, Ordering::Release);
    state.begin_remote_refresh();
    settle(&mut state);
    assert_eq!(
        mock.paths(),
        [
            "/api/v1/node",
            "/api/v1/sources",
            "/api/v1/sources/batch:source-b"
        ]
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.reading_scope, scope(&mock.url, "node-b"));
    assert_eq!(state.feed_items[0].title, "Article b");
}
