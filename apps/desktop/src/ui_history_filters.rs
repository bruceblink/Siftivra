use rune::{El, col, row, text};

use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use crate::ui_kit::text_field;

/// Editing filters only changes the form. Search starts the request explicitly.
pub(super) fn fields(state: &State, theme: ThemeTokens, stack_rows: bool) -> El {
    let query = text_field(
        &state.history_query,
        typography::BODY,
        "history-query",
        "History query (explicit opt-in)",
        "Search remote history",
        theme,
    )
    .w_full()
    .h(typography::CONTROL_HEIGHT)
    .px(10.0)
    .py(6.0)
    .color(theme.text)
    .radius(8.0)
    .border(1.0, theme.control_border)
    .fill(theme.card)
    .on_edit(|state: &mut State| &mut state.history_query);
    let source = text_field(
        &state.history_filters.source,
        typography::BODY,
        "history-source",
        "History source ID (optional)",
        "Any source",
        theme,
    )
    .on_edit(|state: &mut State| &mut state.history_filters.source);
    let since = text_field(
        &state.history_filters.since,
        typography::BODY,
        "history-since",
        "History since (UTC date or timestamp, optional)",
        "Any time",
        theme,
    )
    .on_edit(|state: &mut State| &mut state.history_filters.since);
    let limit = text_field(
        &state.history_filters.limit,
        typography::BODY,
        "history-limit",
        "History result limit (1–100)",
        "20",
        theme,
    )
    .on_edit(|state: &mut State| &mut state.history_filters.limit);
    let filters = if stack_rows {
        col()
            .w_full()
            .gap(typography::CONTROL_GAP)
            .child(field("Source ID", source, theme))
            .child(field("Since", since, theme))
            .child(field("Limit", limit, theme))
    } else {
        row()
            .w_full()
            .gap(typography::CONTROL_GAP)
            .child(field("Source ID", source, theme))
            .child(field("Since", since, theme))
            .child(field("Limit", limit, theme))
    };
    col()
        .w_full()
        .gap(typography::CONTROL_GAP)
        .child(query)
        .child(filters)
}

fn field(label: &'static str, input: El, theme: ThemeTokens) -> El {
    col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(4.0)
        .child(
            text(label)
                .font(typography::CAPTION)
                .color(theme.text_secondary),
        )
        .child(
            input
                .w_full()
                .h(typography::COMPACT_CONTROL_HEIGHT)
                .px(8.0)
                .py(5.0)
                .color(theme.text)
                .radius(8.0)
                .border(1.0, theme.control_border)
                .fill(theme.card),
        )
}
