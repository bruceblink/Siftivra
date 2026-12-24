use std::sync::Arc;

use rune::{El, GrowthSpec, col, el};
use siftivra_core::feed::FeedItem;

use super::hero_panel;
use crate::design_system::ThemeTokens;
use crate::reading_ui::feed_item_row;
use crate::state::{FEED_ROW_HEIGHT, State};

pub(super) fn feed_rows(
    items: Arc<Vec<FeedItem>>,
    selected_id: Option<String>,
    theme: ThemeTokens,
    restoring: bool,
) -> El {
    let item_keys = Arc::clone(&items);
    let item_rows = items;
    let rows = col()
        .key("feed-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            item_keys.len(),
            FEED_ROW_HEIGHT as f32,
            move |_: &State, index| format!("item-{}", item_keys[index].id).into(),
            move |state: &State, index| {
                feed_item_row(&item_rows[index], selected_id.as_deref(), state, theme)
            },
        );
    // Snap only the refresh that changes virtual indices. Normal control
    // interactions retain their usual motion.
    if restoring {
        rows.instant_changes()
    } else {
        rows
    }
}

pub(super) fn feed_hero(
    state: &State,
    visible_count: usize,
    theme: ThemeTokens,
    stack_rows: bool,
) -> El {
    let hero = hero_panel(state, visible_count, theme, stack_rows);
    // Mount a zero-size child once after the list changes. The hero and its
    // focused controls keep their keys while the offset is restored.
    if state.feed_scroll_restore.is_some() {
        hero.child(el().key("feed-scroll-restore").size(0.0, 0.0).on_mount(
            |state: &mut State, tx| {
                if let Some(offset) = state.feed_scroll_restore.take() {
                    tx.scroll_to_instant_f64("feed-items", 0.0, offset);
                }
            },
        ))
    } else {
        hero
    }
}
