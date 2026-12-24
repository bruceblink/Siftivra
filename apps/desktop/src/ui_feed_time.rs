use rune::{El, col, row, text, tok};

use crate::design_system::ThemeTokens;
use crate::state::{FeedTimeRange, State};
use crate::ui_kit::{ControlSemantics, button};

/// The selection is applied only by the explicit Refresh action.
pub(super) fn toolbar(state: &State, theme: ThemeTokens, stack_rows: bool, actions: Vec<El>) -> El {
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
            .w(if key == "all" { 76.0 } else { 54.0 })
            .h(34.0)
            .tab_always(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.select_feed_time_range(range))
    });
    let control_row = if stack_rows {
        let [a, b, c, d] = controls;
        col()
            .gap(4.0)
            .child(row().gap(4.0).child(a).child(b))
            .child(row().gap(4.0).child(c).child(d))
    } else {
        row().gap(4.0).children(controls)
    };
    let mut result = col()
        .key("feed-time-toolbar")
        .w_full()
        .gap(6.0)
        .child(
            text("Time range")
                .font(tok::type_::LABEL)
                .color(theme.text_secondary),
        )
        .child(control_row);
    if let Some(notice) = state.feed_time_notice() {
        result = result.child(text(notice).color(theme.text_secondary).wrap_anywhere());
    }
    if !actions.is_empty() {
        result = result.child(row().gap(8.0).children(actions));
    }
    result
}
