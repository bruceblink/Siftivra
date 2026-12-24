use rune::{El, ScrollSpec, col};

use crate::design_system::ThemeTokens;
use crate::state::{FeedTypeFilter, State};
use crate::ui_kit::{ControlSemantics, button};

const OPTIONS: [(FeedTypeFilter, &str, &str); 5] = [
    (FeedTypeFilter::All, "All types", "feed-type-all"),
    (FeedTypeFilter::Normal, "Normal", "feed-type-normal"),
    (FeedTypeFilter::Hottest, "Hottest", "feed-type-hottest"),
    (FeedTypeFilter::Realtime, "Realtime", "feed-type-realtime"),
    (FeedTypeFilter::Unknown, "Unknown type", "feed-type-unknown"),
];

pub(super) fn toggle(state: &State, theme: ThemeTokens) -> El {
    let label = OPTIONS
        .iter()
        .find(|(filter, _, _)| *filter == state.feed_type_filter)
        .map_or("All types", |(_, label, _)| *label);
    button(
        "feed-type-toggle",
        format!("Source type · {label}"),
        theme,
        ControlSemantics {
            pressed: state.feed_type_menu_open,
            ..ControlSemantics::interactive()
        },
    )
    .h(34.0)
    .tab_always(true)
    .press_on_return()
    .on_press(|state: &mut State| {
        state.feed_type_menu_open = !state.feed_type_menu_open;
        state.feed_column_menu_open = false;
    })
}

/// The menu stays bounded and scrollable at narrow window sizes.
pub(super) fn menu(state: &State, theme: ThemeTokens) -> Option<El> {
    state.feed_type_menu_open.then(|| {
        let choices = OPTIONS.into_iter().map(|(filter, label, key)| {
            button(
                key,
                label,
                theme,
                ControlSemantics {
                    selected: state.feed_type_filter == filter,
                    ..ControlSemantics::interactive()
                },
            )
            .w_full()
            .h(32.0)
            .tab_always(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.select_feed_type(filter))
        });
        col()
            .w_full()
            .h((OPTIONS.len() as f32 * 36.0).min(180.0))
            .gap(4.0)
            .scroll(ScrollSpec::default())
            .children(choices)
    })
}
