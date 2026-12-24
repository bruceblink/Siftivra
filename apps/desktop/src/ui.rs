use std::collections::BTreeMap;

use rune::{Key, KeyEvent, Tx};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{ALL_SOURCES, safe_external_url};
use crate::state::{State, Workspace};

#[path = "ui_layout.rs"]
mod ui_layout;

use crate::ui_gallery;

pub(crate) use ui_gallery::gallery_scene;

pub(crate) fn view(state: &State, cx: &mut rune::Cx<State>) -> rune::El {
    if state.gallery_mode {
        ui_gallery::view(state, cx)
    } else {
        ui_layout::view(state, cx)
    }
}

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
            let query_matches = normalized_filter.is_empty()
                || item
                    .title
                    .to_lowercase()
                    .contains(normalized_filter.as_str())
                || item
                    .source_ids
                    .iter()
                    .any(|source| source.to_lowercase().contains(normalized_filter.as_str()));
            source_matches && query_matches
        })
        .collect()
}

pub(crate) fn filtered_items_for_state(state: &State) -> Vec<&FeedItem> {
    let source = if state.workspace == Workspace::Feed && state.retained_feed_source_fallback {
        ALL_SOURCES
    } else {
        &state.selected_source
    };
    filtered_items(&state.feed_items, source, &state.filter_text.text)
        .into_iter()
        .filter(|item| {
            let status = state.reading_status(&item.id);
            match state.workspace {
                Workspace::Feed => status != ReadingStatus::Hidden,
                Workspace::Discover => status != ReadingStatus::Hidden,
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
    // Rune dispatches text editing before the application-level key handler.
    // Keep that focus boundary explicit so an input field never turns an
    // editing key into row navigation or an external-link action.
    if state.filter_text.focused
        || state.history_query.focused
        || state.history_filters.focused()
        || state.remote_base_url.focused
    {
        return false;
    }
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

pub(crate) fn source_summary(items: &[FeedItem]) -> Vec<(String, usize)> {
    let mut counts = BTreeMap::new();
    for item in items {
        for source in &item.source_ids {
            *counts.entry(source.clone()).or_insert(0) += 1;
        }
    }
    counts.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::{filtered_items, source_summary};
    use crate::feed::{ALL_SOURCES, load_fixture_items};

    #[test]
    fn source_summary_preserves_stable_counts_for_detail_rail() {
        let items = load_fixture_items().expect("fixture should decode and reduce");

        assert_eq!(
            source_summary(&items),
            vec![("hackernews".to_owned(), 2), ("rust-blog".to_owned(), 2)]
        );
    }

    #[test]
    fn global_search_matches_source_ids_as_well_as_titles() {
        let items = load_fixture_items().expect("fixture should decode and reduce");
        let visible = filtered_items(&items, ALL_SOURCES, "rust-blog");

        assert_eq!(visible.len(), 2);
        assert!(
            visible
                .iter()
                .all(|item| item.source_ids.contains("rust-blog"))
        );
    }
}
