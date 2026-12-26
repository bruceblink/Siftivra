use crate::state::State;

pub(super) fn filter_status(state: &State, visible_count: usize) -> String {
    let reading_persistence_status = bounded_error_suffix(
        state
            .reader_identity
            .error
            .as_deref()
            .or(state.reading_persistence_error.as_deref()),
    );
    let history_persistence_status =
        bounded_error_suffix(state.history_persistence_error.as_deref());
    let reading_activity = state.reading_persistence_activity_suffix();
    let search_mode = state
        .history_search_mode_label()
        .map_or_else(String::new, |mode| format!(" · {mode}"));
    let retained = if state.workspace == crate::state::Workspace::Feed
        && state.retained_feed_source_fallback
    {
        " · showing previous sources"
    } else {
        ""
    };
    format!(
        "Showing {visible_count} · source: {} · saved: {} · {}{retained}{search_mode}{reading_persistence_status}{history_persistence_status}{reading_activity}",
        state.selected_source_name(),
        state.article_saved_count(),
        state.reader_storage_label(),
    )
}

fn bounded_error_suffix(error: Option<&str>) -> String {
    const MAX_ERROR_CHARS: usize = 24;
    let Some(error) = error else {
        return String::new();
    };
    let mut chars = error.chars();
    let bounded = chars.by_ref().take(MAX_ERROR_CHARS).collect::<String>();
    let suffix = if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        bounded
    };
    format!(" · {suffix}")
}
