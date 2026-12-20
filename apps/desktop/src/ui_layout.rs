use std::sync::Arc;

use rune::tok;
use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, row, text, text_input};
use siftivra_core::feed::FeedItem;

use crate::feed::{ALL_SOURCES, DEFAULT_REMOTE_BASE_URL};
use crate::reading_ui::feed_item_row;
use crate::state::{FEED_ROW_HEIGHT, State, Workspace};

use super::filtered_items_for_state;

#[path = "ui_components.rs"]
mod ui_components;

use ui_components::{
    brand, detail_panel, hero_panel, pill, reading_summary, source_button, summary_panel,
    workspace_copy, workspace_nav_button,
};

fn visible_items_for_view(state: &State) -> Arc<Vec<FeedItem>> {
    Arc::new(
        filtered_items_for_state(state)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}

fn filter_status(state: &State, visible_count: usize) -> String {
    let persistence_status = state
        .reading_persistence_error
        .as_deref()
        .map(|error| format!(" · {error}"))
        .unwrap_or_default();
    format!(
        "Showing {visible_count} · source: {} · saved: {}{persistence_status}",
        state.selected_source_name(),
        state.saved_count(),
    )
}

fn sidebar(state: &State, theme: tok::Theme) -> El {
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label("Select all sources")
            .focusable(true)
            .focus_selected(state.selected_source == ALL_SOURCES)
            .h(34.0)
            .w_full()
            .px(10.0)
            .center_y()
            .radius(9.0)
            .fill(if state.selected_source == ALL_SOURCES {
                tok::accent(0, true)
            } else {
                theme.bg
            })
            .on_press(|state: &mut State| state.selected_source = ALL_SOURCES.to_owned())
            .child(text("All sources").color(theme.text)),
    )
    .chain(
        state
            .source_options
            .iter()
            .map(|source| source_button(source, state, theme)),
    );
    let feed_nav = workspace_nav_button("◈", "Feed", state.workspace == Workspace::Feed, theme)
        .on_press(|state: &mut State| state.set_workspace(Workspace::Feed));
    let history_nav = workspace_nav_button(
        "⌕",
        "History archive",
        state.workspace == Workspace::History,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::History));
    let reading_nav = workspace_nav_button(
        "▣",
        "Reading list",
        state.workspace == Workspace::ReadingList,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::ReadingList));
    let hidden_nav = workspace_nav_button("×", "Hidden", state.workspace == Workspace::Hidden, theme)
        .on_press(|state: &mut State| state.set_workspace(Workspace::Hidden));
    col()
        .key("workspace-sidebar")
        .w(220.0)
        .shrink()
        .h_full()
        .padding(14.0)
        .gap(9.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(brand(theme))
        .child(text("WORKSPACE").color(theme.text_secondary))
        .child(feed_nav)
        .child(history_nav)
        .child(reading_nav)
        .child(hidden_nav)
        .child(text("SOURCES").color(theme.text_secondary))
        .child(
            col()
                .key("source-list")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(4.0)
                .scroll(ScrollSpec::default())
                .children(source_buttons),
        )
        .child(
            col()
                .key("remote-status")
                .w_full()
                .padding(9.0)
                .gap(2.0)
                .radius(9.0)
                .fill(theme.bg)
                .child(text("LatestNews").color(theme.text))
                .child(text("Remote access is explicit opt-in.").color(theme.text_secondary)),
        )
}

fn toolbar(state: &State, filter_status: String, theme: tok::Theme) -> El {
    let discover_button = el()
        .key("remote-discover")
        .role("button")
        .label("Discover remote sources (explicit opt-in)")
        .focusable(true)
        .size(170.0, 36.0)
        .radius(9.0)
        .center()
        .fill(theme.bg)
        .on_press(|state: &mut State| state.begin_source_discovery())
        .child(text("Discover sources").color(theme.text));
    let remote_button = el()
        .key("remote-refresh")
        .role("button")
        .label("Connect to real service (explicit opt-in)")
        .focusable(true)
        .size(170.0, 36.0)
        .radius(9.0)
        .center()
        .fill(theme.bg)
        .on_press(|state: &mut State| state.begin_remote_refresh())
        .child(text("Connect service").color(theme.text));
    let history_query_input = (state.workspace == Workspace::History).then(|| {
        text_input(&state.history_query, tok::type_::BODY)
            .key("history-query")
            .label("History query (explicit opt-in)")
            .placeholder("Search remote history", theme.text_secondary)
            .single_line()
            .w_full()
            .h(36.0)
            .on_edit(|state: &mut State| &mut state.history_query)
    });
    let action_buttons = if state.workspace == Workspace::History {
        vec![]
    } else {
        vec![discover_button, remote_button]
    };
    col()
        .key("feed-toolbar")
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row()
                .w_full()
                .gap(7.0)
                .child(text("Scope").color(theme.text_secondary))
                .child(pill(workspace_copy(state.workspace).0, true, theme))
                .child(pill(format!("Source · {}", state.selected_source_name()), false, theme))
                .child(text(filter_status).color(theme.text_secondary)),
        )
        .child(
            row()
                .w_full()
                .gap(7.0)
                .child(text("Filters").color(theme.text_secondary))
                .child(text("Use the search field above to filter titles or sources")
                    .color(theme.text_secondary)),
        )
        .child(
            text_input(&state.remote_base_url, tok::type_::BODY)
                .key("remote-base-url")
                .label("Remote base URL (explicit opt-in)")
                .placeholder(DEFAULT_REMOTE_BASE_URL, theme.text_secondary)
                .single_line()
                .w_full()
                .h(36.0)
                .on_edit(|state: &mut State| &mut state.remote_base_url),
        )
        .children(history_query_input)
        .child(row().gap(8.0).children(action_buttons))
}

fn feed_panel(
    state: &State,
    visible_items: Arc<Vec<FeedItem>>,
    theme: tok::Theme,
) -> El {
    let visible_count = visible_items.len();
    let selected_id = state.selected_item.clone();
    let item_keys = Arc::clone(&visible_items);
    let item_rows = Arc::clone(&visible_items);
    let feed_scope = format!(
        "{:?}|{}|{}",
        state.workspace, state.selected_source, state.filter_text.text
    );
    let feed_rows = col()
        .key("feed-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            visible_count,
            FEED_ROW_HEIGHT as f32,
            move |_: &State, index| format!("item-{}", item_keys[index].id).into(),
            move |state: &State, index| {
                feed_item_row(&item_rows[index], selected_id.as_deref(), state, theme)
            },
        );
    let empty_label = match state.workspace {
        Workspace::History => {
            "No history results yet. Enter a query and search the selected service."
        }
        Workspace::ReadingList => "No saved items yet. Use Save on a Feed row to build this list.",
        Workspace::Hidden => "No hidden items. Hidden rows can be restored from this workspace.",
        Workspace::Feed => "No items match this source and title filter.",
    };
    let empty_state = (visible_items.is_empty()).then(|| {
        col()
            .key("empty-state")
            .w_full()
            .padding(24.0)
            .center()
            .child(text(empty_label).color(theme.text_secondary))
    });
    let status = filter_status(state, visible_count);
    col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_full()
        .gap(10.0)
        .child(hero_panel(state, visible_count, theme))
        .child(toolbar(state, status, theme))
        .child(
            col()
                .key("feed-items")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .scroll(ScrollSpec::default())
                .on_scroll_offset_state::<State>(move |state, pos, _tx| {
                    state.record_feed_scroll(
                        visible_count,
                        f64::from(pos.offset[1]),
                        f64::from(pos.viewport[1]),
                        &feed_scope,
                    );
                })
                .children(empty_state)
                .child(feed_rows),
        )
}

fn right_rail(state: &State, visible_items: &Arc<Vec<FeedItem>>, theme: tok::Theme) -> El {
    let selected_item = state
        .selected_item
        .as_deref()
        .and_then(|id| visible_items.iter().find(|item| item.id == id));
    col()
        .w(250.0)
        .shrink()
        .min_w(200.0)
        .h_full()
        .gap(10.0)
        .child(detail_panel(selected_item, state, theme))
        .child(reading_summary(visible_items, state, theme))
        .child(summary_panel(visible_items, theme))
}

fn topbar(state: &State, theme: tok::Theme) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text_input(&state.filter_text, tok::type_::BODY)
                .key("global-search")
                .label("Search title or source")
                .placeholder("Search title or source", theme.text_secondary)
                .single_line()
                .w(420.0)
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.filter_text),
        )
        .child(text("Siftivra / LatestNews reference").color(theme.text_secondary))
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let visible_items = visible_items_for_view(state);
    let main = col()
        .grow(1.0)
        .h_full()
        .padding(14.0)
        .gap(12.0)
        .fill(theme.bg)
        .child(topbar(state, theme))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .gap(12.0)
                .child(feed_panel(state, Arc::clone(&visible_items), theme))
                .child(right_rail(state, &visible_items, theme)),
        );
    row()
        .w_full()
        .h_full()
        .child(sidebar(state, theme))
        .child(main)
}
