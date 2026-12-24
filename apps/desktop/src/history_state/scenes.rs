use super::*;

pub(crate) fn history_fixture_scene(state: &mut State) {
    const ARTICLE_ID: &str = "history-fixture-article";
    const EVENT_ID: &str = "history-fixture-event";
    const SOURCE_ID: &str = "history-fixture-source";

    state.set_workspace(Workspace::History);
    state.use_local_reading_scope();
    let article = FeedItem::new(
        ARTICLE_ID,
        "History fixture article",
        "https://example.test/history-fixture-article",
        "2026-12-20T03:00:00Z",
        SOURCE_ID,
    );
    let event_item = FeedItem::new(
        "history-fixture-event-item",
        "History fixture event item",
        "https://example.test/history-fixture-event-item",
        "2026-12-20T03:00:00Z",
        SOURCE_ID,
    );

    state.status = FeedStatus::HistoryRefreshed;
    state.feed_items = vec![article.clone()];
    state.selected_item = Some(ARTICLE_ID.to_owned());
    state.source_options = source_options_for_items(&state.feed_items);
    state.selected_source = crate::feed::ALL_SOURCES.to_owned();
    state.history_event_ids = BTreeMap::from([(ARTICLE_ID.to_owned(), EVENT_ID.to_owned())]);
    state.history_results_base_url = None;
    state.history_results_request = None;
    state.history_search_mode = None;
    state.history_results_previous = false;
    state.history_event_session = None;
    state.history_event_id = Some(EVENT_ID.to_owned());
    state.history_event_article_id = None;
    state.history_event_items = vec![event_item];
    state.history_event_error = None;
    state.history_event_dropped_rows = 0;
    state.history_event_reload_required = false;
    state.history_event_view_start = 0;
    state.refreshed = false;
}

pub(crate) fn history_scene(state: &mut State) {
    let _ = history_scene_with_inputs(
        state,
        std::env::var(crate::feed::REMOTE_BASE_URL_ENV).ok(),
        std::env::var(crate::feed::HISTORY_QUERY_ENV).ok(),
    );
}

pub(crate) fn history_scene_with_inputs(
    state: &mut State,
    base_url: Option<String>,
    query: Option<String>,
) -> bool {
    // The named scene must enter the archive workspace even when its explicit
    // remote configuration is invalid, so the visible error belongs to the
    // requested workspace rather than the offline Feed view.
    state.set_workspace(Workspace::History);
    let Some(base_url) = base_url else {
        state.cancel_remote_refresh();
        state.status =
            FeedStatus::HistoryError("history scene requires SIFTIVRA_REMOTE_BASE_URL".into());
        return false;
    };
    let query = query.unwrap_or_else(|| DEFAULT_HISTORY_QUERY.to_owned());
    if query.trim().is_empty() {
        state.cancel_remote_refresh();
        state.status = FeedStatus::HistoryError("history query must not be empty".into());
        return false;
    }
    state.remote_base_url = TextEdit::new(base_url);
    state.begin_history_refresh(query);
    state.has_remote_work()
}
