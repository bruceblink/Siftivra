use std::collections::BTreeMap;

use crate::feed::safe_external_url;
use crate::state::State;
#[cfg(test)]
pub(crate) use crate::state::filtered_items;
pub(crate) use crate::state::filtered_items_for_state;
use rune::{Key, KeyEvent, Tx};
use siftivra_core::feed::FeedItem;

#[path = "ui_briefing.rs"]
mod ui_briefing;
#[path = "ui_layout.rs"]
mod ui_layout;

use crate::ui_gallery;

pub(crate) use ui_gallery::gallery_scene;

pub(crate) fn view(state: &State, cx: &mut rune::Cx<State>) -> rune::El {
    if state.gallery_mode {
        ui_gallery::view(state, cx)
    } else if state.briefing_open {
        ui_briefing::view(state, cx)
    } else {
        ui_layout::view(state, cx)
    }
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
    if state.briefing_open {
        if ui_briefing::history_on_key(state, event, tx) {
            return true;
        }
        if matches!(event.key, Key::Escape) {
            if state.pending_quit != crate::state::PendingQuitState::Idle {
                return false;
            }
            if state.briefing.selected_evidence().is_some() {
                state.briefing_close_evidence();
                return true;
            }
            if state.briefing.compact_layout && state.briefing.compact_detail {
                state.briefing_back_to_list();
                return true;
            }
            if state.briefing.filters_open {
                state.briefing_toggle_filters();
                tx.focus("briefing-filters", true);
                return true;
            }
            if state.briefing.controls_open {
                state.briefing_toggle_controls();
                tx.focus("briefing-local-files", true);
                return true;
            }
            state.close_briefing();
            tx.focus("workspace-briefing", true);
            return true;
        }
        return false;
    }
    if let Some(panel) = state.utility_panel {
        if matches!(event.key, Key::Escape) {
            state.close_utility_panel();
            let key = match panel {
                crate::state::UtilityPanel::Settings => "settings-open",
                crate::state::UtilityPanel::Account => "account-open",
            };
            tx.focus(key, true);
            return true;
        }
        return false;
    }
    if matches!(&event.key, Key::Escape)
        && (state.feed_column_menu_open || state.feed_type_menu_open)
    {
        state.feed_column_menu_open = false;
        state.feed_type_menu_open = false;
        return true;
    }
    // Rune dispatches text editing before the application-level key handler.
    // Keep that focus boundary explicit so an input field never turns an
    // editing key into row navigation or an external-link action.
    if state.filter_text.focused || state.history_query.focused || state.history_filters.focused() {
        return false;
    }
    if matches!(&event.key, Key::Down | Key::Up | Key::Escape) {
        state.clear_event_article_selection();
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
