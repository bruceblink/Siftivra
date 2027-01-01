use rune::{El, col, row, text};

use crate::design_system::{ThemeTokens, typography};
use crate::state::{FeedTimeRange, State};
use crate::ui_kit::{ControlSemantics, button};

/// The selection is applied only by the explicit Refresh action.
pub(super) fn toolbar(state: &State, theme: ThemeTokens, actions: Vec<El>) -> El {
    let ranges = [
        (FeedTimeRange::All, "all"),
        (FeedTimeRange::Day, "day"),
        (FeedTimeRange::ThreeDays, "three-days"),
        (FeedTimeRange::Week, "week"),
    ];
    let controls = ranges.map(|(range, key)| {
        let semantics = ControlSemantics {
            selected: state.feed_time_range == range,
            ..ControlSemantics::interactive()
        };
        button(format!("feed-time-{key}"), range.label(), theme, semantics)
            .w(0.0)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .h(typography::COMPACT_CONTROL_HEIGHT)
            .tab_always(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.select_feed_time_range(range))
    });
    // The feed's minimum width fits all four labels. Keep this row independent
    // of the wider breakpoint needed by the column and type filters.
    let control_row = row()
        .w_full()
        .gap(typography::CONTROL_GAP)
        .children(controls);
    let mut result = col()
        .key("feed-time-toolbar")
        .w_full()
        .gap(typography::CONTROL_GAP)
        .child(
            row()
                .key("feed-time-heading")
                .w_full()
                .center_y()
                .justify_between()
                .child(
                    text("Time range")
                        .font(typography::CAPTION)
                        .color(theme.text_secondary),
                )
                .children(actions),
        )
        .child(control_row);
    if let Some(notice) = state.feed_time_notice() {
        result = result.child(
            text(notice)
                .font(typography::META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    result
}

#[cfg(test)]
#[path = "ui_feed_time_tests.rs"]
mod tests;
