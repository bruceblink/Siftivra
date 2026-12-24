use rune::{El, Tx, text};

use crate::design_system::ThemeTokens;
use crate::state::State;
use crate::ui_kit::{ControlSemantics, button};

pub(super) fn feed_new_items_button(state: &State, theme: ThemeTokens) -> Option<El> {
    let count = state.feed_new_items_count();
    let limited = state.feed_new_items_limited();
    if count == 0 {
        return limited.then(|| {
            text("Tracking paused")
                .role("status")
                .label("New article tracking paused for this Feed")
                .color(theme.text_secondary)
        });
    }
    let noun = if count == 1 { "article" } else { "articles" };
    let amount = if limited {
        format!("≥{count}")
    } else {
        count.to_string()
    };
    Some(
        button(
            "feed-new-items",
            format!("New · {amount}"),
            theme,
            ControlSemantics::interactive(),
        )
        .label(format!("Jump to top to view {amount} newly loaded {noun}"))
        .w(105.0)
        .h(34.0)
        .on_press(|state: &mut State, tx: &mut Tx| {
            state.acknowledge_feed_new_items();
            tx.scroll_to_instant("feed-items", 0.0, 0.0);
            tx.focus("refresh", true);
        }),
    )
}
