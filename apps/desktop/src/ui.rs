use std::collections::BTreeMap;

use rune::tok::{self, type_};
use std::sync::Arc;

use rune::{Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text, text_input};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{
    ALL_SOURCES, DEFAULT_REMOTE_BASE_URL, SourceOption, load_remote_history, safe_external_url,
};
use crate::reading_ui::feed_item_row;
use crate::state::{FEED_ROW_HEIGHT, State, Workspace};

pub(crate) fn filtered_items<'a>(
    items: &'a [FeedItem],
    selected_source: &str,
    filter_text: &str,
) -> Vec<&'a FeedItem> {
    let normalized_filter = filter_text.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            let source_matches =
                selected_source == ALL_SOURCES || item.source_ids.contains(selected_source);
            let title_matches = normalized_filter.is_empty()
                || item
                    .title
                    .to_lowercase()
                    .contains(normalized_filter.as_str());
            source_matches && title_matches
        })
        .collect()
}

pub(crate) fn filtered_items_for_state(state: &State) -> Vec<&FeedItem> {
    filtered_items(
        &state.feed_items,
        &state.selected_source,
        &state.filter_text.text,
    )
    .into_iter()
    .filter(|item| {
        let status = state.reading_status(&item.id);
        match state.workspace {
            Workspace::Feed => status != ReadingStatus::Hidden,
            Workspace::History => status != ReadingStatus::Hidden,
            Workspace::ReadingList => status == ReadingStatus::Saved,
            Workspace::Hidden => status == ReadingStatus::Hidden,
        }
    })
    .collect()
}

pub(crate) fn next_selected_item(
    visible_items: &[&FeedItem],
    selected_id: Option<&str>,
    move_down: bool,
) -> Option<String> {
    if visible_items.is_empty() {
        return None;
    }
    let current_index =
        selected_id.and_then(|id| visible_items.iter().position(|item| item.id == id));
    let index = match (current_index, move_down) {
        (Some(index), true) => index.saturating_add(1).min(visible_items.len() - 1),
        (Some(index), false) => index.saturating_sub(1),
        (None, true) => 0,
        (None, false) => visible_items.len() - 1,
    };
    Some(visible_items[index].id.clone())
}

pub(crate) fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let visible_items = filtered_items_for_state(state);
    match &event.key {
        Key::Down | Key::Up => {
            let move_down = matches!(&event.key, Key::Down);
            state.selected_item =
                next_selected_item(&visible_items, state.selected_item.as_deref(), move_down);
            if let Some(item_id) = state.selected_item.as_deref() {
                tx.scroll_into_view_in("feed-items", format!("item-{item_id}"));
            }
            true
        }
        Key::Enter => {
            let Some(selected_id) = state.selected_item.as_deref() else {
                return false;
            };
            let Some(item) = visible_items
                .into_iter()
                .find(|item| item.id == selected_id)
            else {
                return false;
            };
            let Some(url) = safe_external_url(&item.url) else {
                return true;
            };
            let _ = tx.open_url(url);
            true
        }
        Key::Escape if state.selected_item.is_some() => {
            state.selected_item = None;
            true
        }
        _ => false,
    }
}

fn source_button(source: &SourceOption, state: &State, theme: tok::Theme) -> El {
    let selected = state.selected_source == source.id;
    let source_id = source.id.clone();
    let label = source.name.clone();
    row()
        .key(format!("source-{}", source.id))
        .role("button")
        .label(format!("Select source {}", source.name))
        .focusable(true)
        .focus_selected(selected)
        .h(36.0)
        .px(12.0)
        .center_y()
        .radius(6.0)
        .fill(if selected {
            tok::accent(0, true)
        } else {
            theme.card
        })
        .on_press(move |state: &mut State| state.selected_source = source_id.clone())
        .child(text(label).color(theme.text))
}

fn workspace_nav_button(label: &str, active: bool, theme: tok::Theme) -> El {
    row()
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .h(34.0)
        .w_full()
        .px(8.0)
        .center_y()
        .radius(6.0)
        .fill(if active {
            tok::accent(0, true)
        } else {
            theme.card
        })
        .child(text(label.to_owned()).color(theme.text))
}

fn detail_panel(selected_item: Option<&FeedItem>, theme: tok::Theme) -> El {
    let mut panel = col()
        .key("article-detail")
        .w(220.0)
        .shrink()
        .min_w(180.0)
        .h_full()
        .padding(12.0)
        .gap(8.0)
        .radius(8.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Article detail").font(type_::BODY).color(theme.text));
    let Some(item) = selected_item else {
        return panel
            .child(text("Use Up or Down to select an article.").color(theme.text_secondary));
    };
    let source_names = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    panel = panel
        .child(text(item.title.clone()).color(theme.text))
        .child(text(format!("Source: {source_names}")).color(theme.text_secondary))
        .child(text(format!("Time: {}", item.published_at)).color(theme.text_secondary))
        .child(text("Selected · ready to open").color(tok::accent(0, true)));
    if let Some(url) = safe_external_url(&item.url) {
        panel = panel.child(
            el().key("detail-open")
                .role("button")
                .label("Open selected article")
                .focusable(true)
                .h(34.0)
                .w_full()
                .center()
                .radius(6.0)
                .fill(tok::accent(0, true))
                .href(url.to_owned())
                .child(text("Open article").color(theme.text)),
        );
    }
    panel
}

pub(crate) fn source_summary(items: &[FeedItem]) -> Vec<(String, usize)> {
    let mut counts = BTreeMap::new();
    for item in items {
        for source in &item.source_ids {
            *counts.entry(source.clone()).or_insert(0) += 1;
        }
    }
    counts.into_iter().collect()
}

fn summary_panel(items: &[FeedItem], theme: tok::Theme) -> El {
    let summaries = source_summary(items);
    let mut panel = col()
        .key("source-summary")
        .w(220.0)
        .shrink()
        .min_w(180.0)
        .padding(12.0)
        .gap(6.0)
        .radius(8.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Source distribution").color(theme.text));
    if summaries.is_empty() {
        return panel.child(text("No sources yet").color(theme.text_secondary));
    }
    for (source, count) in summaries.into_iter().take(6) {
        panel = panel.child(
            row()
                .w_full()
                .h(26.0)
                .px(6.0)
                .center_y()
                .radius(5.0)
                .fill(theme.bg)
                .child(text(format!("{source} · {count}")).color(theme.text)),
        );
    }
    panel
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let visible_items = Arc::new(
        filtered_items_for_state(state)
        .into_iter()
        .cloned()
        .collect::<Vec<_>>(),
    );
    let visible_count = visible_items.len();
    let filter_label = if state.filter_text.text.trim().is_empty() {
        "none"
    } else {
        state.filter_text.text.trim()
    };
    let persistence_status = state
        .reading_persistence_error
        .as_deref()
        .map(|error| format!(" · {error}"))
        .unwrap_or_default();
    let filter_status = format!(
        "Showing {} item(s) · Source: {} · Title filter: {filter_label} · Saved: {}{}",
        visible_count,
        state.selected_source_name(),
        state.saved_count(),
        persistence_status,
    );
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label("Select all sources")
            .focusable(true)
            .focus_selected(state.selected_source == ALL_SOURCES)
            .h(32.0)
            .w_full()
            .px(8.0)
            .center_y()
            .radius(6.0)
            .fill(if state.selected_source == ALL_SOURCES {
                tok::accent(0, true)
            } else {
                theme.card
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
        text(empty_label)
            .key("empty-state")
            .color(theme.text_secondary)
    });
    let fixture_button = el()
        .key("refresh")
        .role("button")
        .label("Refresh fixture")
        .focusable(true)
        .size(150.0, 36.0)
        .radius(6.0)
        .center()
        .fill(tok::accent(0, true))
        .on_press(|state: &mut State| state.refresh_fixture())
        .child(text("Refresh").color(theme.text));
    let discover_button = el()
        .key("remote-discover")
        .role("button")
        .label("Discover remote sources (explicit opt-in)")
        .focusable(true)
        .size(190.0, 36.0)
        .radius(6.0)
        .center()
        .fill(theme.card)
        .on_press(|state: &mut State| state.begin_source_discovery())
        .child(text("Discover sources").color(theme.text));
    let remote_button = el()
        .key("remote-refresh")
        .role("button")
        .label("Connect to real service (explicit opt-in)")
        .focusable(true)
        .size(190.0, 36.0)
        .radius(6.0)
        .center()
        .fill(theme.card)
        .on_press(|state: &mut State| state.begin_remote_refresh())
        .child(text("Connect service").color(theme.text));
    let history_button = el()
        .key("history-search")
        .role("button")
        .label("Search remote history (explicit opt-in)")
        .focusable(true)
        .size(190.0, 36.0)
        .radius(6.0)
        .center()
        .fill(tok::accent(0, true))
        .on_press(|state: &mut State| {
            let query = state.history_query.text.clone();
            state.begin_history_refresh_with(query, load_remote_history);
        })
        .child(text("Search history").color(theme.text));
    let selected_item = state
        .selected_item
        .as_deref()
        .and_then(|id| visible_items.iter().find(|item| item.id == id));
    let feed_nav = workspace_nav_button("Feed", state.workspace == Workspace::Feed, theme)
        .on_press(|state: &mut State| state.set_workspace(Workspace::Feed));
    let history_nav = workspace_nav_button(
        "History archive",
        state.workspace == Workspace::History,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::History));
    let reading_nav = workspace_nav_button(
        "Reading list",
        state.workspace == Workspace::ReadingList,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::ReadingList));
    let hidden_nav = workspace_nav_button(
        "Hidden",
        state.workspace == Workspace::Hidden,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::Hidden));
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
        vec![history_button]
    } else {
        vec![discover_button, fixture_button, remote_button]
    };
    let sidebar = col()
        .key("workspace-sidebar")
        .w(168.0)
        .shrink()
        .h_full()
        .padding(12.0)
        .gap(8.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Siftivra").font(type_::TITLE).color(theme.text))
        .child(text("Discover what matters").color(theme.text_secondary))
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
        .child(text("Remote access is explicit opt-in.").color(theme.text_secondary));
    let toolbar = col()
        .key("feed-toolbar")
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(8.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row().w_full().gap(8.0).children([
                text(match state.workspace {
                    Workspace::Feed => "Unified Feed",
                    Workspace::History => "History archive",
                    Workspace::ReadingList => "Reading list",
                    Workspace::Hidden => "Hidden items",
                })
                .font(type_::TITLE)
                .color(theme.text),
                text(state.status.label())
                    .key("status")
                    .color(theme.text_secondary),
                text(filter_status.clone())
                    .key("filter-status")
                    .color(theme.text_secondary),
            ]),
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
        .child(
            text_input(&state.filter_text, tok::type_::BODY)
                .key("title-filter")
                .label("Filter by title")
                .placeholder("Search title or keyword", theme.text_secondary)
                .single_line()
                .w_full()
                .h(36.0)
                .on_edit(|state: &mut State| &mut state.filter_text),
        )
        .children(history_query_input)
        .child(
            row()
                .gap(8.0)
                .children(action_buttons),
        );
    let feed_panel = col()
        .key("feed-panel")
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h_full()
        .gap(8.0)
        .child(toolbar)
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
                .child(feed_rows)
                .children(empty_state),
        );
    let right_rail = col()
        .key("right-rail")
        .w(220.0)
        .shrink()
        .min_w(180.0)
        .h_full()
        .gap(8.0)
        .child(detail_panel(selected_item, theme))
        .child(summary_panel(&visible_items, theme));
    row()
        .w_full()
        .h_full()
        .gap(10.0)
        .padding(14.0)
        .fill(theme.bg)
        .child(sidebar)
        .child(feed_panel)
        .child(right_rail)
}

#[cfg(test)]
mod tests {
    use super::source_summary;
    use crate::feed::load_fixture_items;

    #[test]
    fn source_summary_preserves_stable_counts_for_detail_rail() {
        let items = load_fixture_items().expect("fixture should decode and reduce");

        assert_eq!(
            source_summary(&items),
            vec![("hackernews".to_owned(), 2), ("rust-blog".to_owned(), 2)]
        );
    }
}
