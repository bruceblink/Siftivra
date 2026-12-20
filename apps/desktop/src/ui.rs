use rune::tok::{self, type_};
use std::sync::Arc;

use rune::{Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, Tx, col, el, row, text, text_input};
use siftivra_core::feed::FeedItem;

use crate::feed::{ALL_SOURCES, DEFAULT_REMOTE_BASE_URL, SourceOption, safe_external_url};
use crate::state::{FEED_ROW_HEIGHT, State};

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
    let visible_items = filtered_items(
        &state.feed_items,
        &state.selected_source,
        &state.filter_text.text,
    );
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

fn feed_item_row(item: &FeedItem, selected_id: Option<&str>, theme: tok::Theme) -> El {
    let selected = selected_id == Some(item.id.as_str());
    let source_names = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let mut item_row = col()
        .key(format!("item-{}", item.id))
        .label(format!("Open article {}", item.title))
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(FEED_ROW_HEIGHT as f32)
        .gap(4.0)
        .padding(10.0)
        .radius(6.0)
        .fill(if selected {
            tok::accent(0, true)
        } else {
            theme.card
        });
    if let Some(url) = safe_external_url(&item.url) {
        item_row = item_row.href(url.to_owned());
    }
    item_row
        .child(text(item.title.clone()).color(theme.text))
        .child(
            text(format!(
                "Source: {source_names} · Time: {}",
                item.published_at
            ))
            .color(theme.text),
        )
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let visible_items = Arc::new(
        filtered_items(
            &state.feed_items,
            &state.selected_source,
            &state.filter_text.text,
        )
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
    let filter_status = format!(
        "Showing {} item(s) · Source: {} · Title filter: {filter_label}",
        visible_count,
        state.selected_source_name(),
    );
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label("Select all sources")
            .focusable(true)
            .focus_selected(state.selected_source == ALL_SOURCES)
            .h(36.0)
            .px(12.0)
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
    let feed_scope = format!("{}|{}", state.selected_source, state.filter_text.text);
    let feed_rows = col()
        .key("feed-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            visible_count,
            FEED_ROW_HEIGHT as f32,
            move |_: &State, index| format!("item-{}", item_keys[index].id).into(),
            move |_: &State, index| feed_item_row(&item_rows[index], selected_id.as_deref(), theme),
        );
    let empty_state = (visible_items.is_empty()).then(|| {
        text("No items match this source and title filter.")
            .key("empty-state")
            .color(theme.text)
    });
    let fixture_button = el()
        .key("refresh")
        .role("button")
        .label("Refresh fixture")
        .focusable(true)
        .size(180.0, 44.0)
        .radius(8.0)
        .center()
        .fill(tok::accent(0, true))
        .on_press(|state: &mut State| state.refresh_fixture())
        .child(text("Refresh fixture"));
    let discover_button = el()
        .key("remote-discover")
        .role("button")
        .label("Discover remote sources (explicit opt-in)")
        .focusable(true)
        .size(210.0, 44.0)
        .radius(8.0)
        .center()
        .fill(theme.card)
        .on_press(|state: &mut State| state.begin_source_discovery())
        .child(text("Discover sources (opt-in)"));
    let remote_button = el()
        .key("remote-refresh")
        .role("button")
        .label("Connect to real service (explicit opt-in)")
        .focusable(true)
        .size(240.0, 44.0)
        .radius(8.0)
        .center()
        .fill(theme.card)
        .on_press(|state: &mut State| state.begin_remote_refresh())
        .child(text("Connect real service (opt-in)"));
    col()
        .w_full()
        .h_full()
        .padding(24.0)
        .gap(12.0)
        .fill(theme.bg)
        .child(text("Siftivra").font(type_::TITLE).color(theme.text))
        .child(text(state.status.label()).key("status").color(theme.text))
        .child(text("Sources").color(theme.text))
        .child(
            row()
                .key("source-picker")
                .w_full()
                .h(44.0)
                .gap(8.0)
                .scroll_x()
                .children(source_buttons),
        )
        .child(
            text_input(&state.remote_base_url, tok::type_::BODY)
                .key("remote-base-url")
                .label("Remote base URL (explicit opt-in)")
                .placeholder(DEFAULT_REMOTE_BASE_URL, theme.text)
                .single_line()
                .w_full()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.remote_base_url),
        )
        .child(
            text("The remote service is contacted only after explicit opt-in.").color(theme.text),
        )
        .child(
            text_input(&state.filter_text, tok::type_::BODY)
                .key("title-filter")
                .label("Filter by title")
                .placeholder("Filter titles", theme.text)
                .single_line()
                .w_full()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.filter_text),
        )
        .child(text(filter_status).key("filter-status").color(theme.text))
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
                .child(feed_rows),
        )
        .children(empty_state)
        .child(
            row()
                .gap(8.0)
                .children([discover_button, fixture_button, remote_button]),
        )
}
