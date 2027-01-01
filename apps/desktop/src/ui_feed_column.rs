use rune::{El, ScrollSpec, col, row, text};

use crate::design_system::{ThemeTokens, typography};
use crate::state::{FeedColumnFilter, State};
use crate::ui_kit::{ControlSemantics, button};

pub(super) fn menu_height(count: usize) -> f32 {
    (count as f32 * typography::COMPACT_CONTROL_HEIGHT
        + count.saturating_sub(1) as f32 * typography::CONTROL_GAP)
        .min(180.0)
}

/// Keep the full selected value available to assistive technology and help
/// while bounding long source names within an evenly sized control.
pub(super) fn filter_toggle(
    key: &'static str,
    visible: String,
    accessible: String,
    open: bool,
    theme: ThemeTokens,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(accessible.clone())
        .help(accessible)
        .focusable(true)
        .tab_always(true)
        .press_on_return()
        .a11y_selected(open)
        .w(0.0)
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .h(typography::COMPACT_CONTROL_HEIGHT)
        .px(8.0)
        .center()
        .radius(theme.radius.control)
        .border(1.0, theme.control_border)
        .fill(if open { theme.selected } else { theme.surface })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(
            text(visible)
                .font(typography::ACTION)
                .color(theme.text)
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
}

/// Group the two local filters and keep their menus below the controls.
pub(super) fn toolbar(state: &State, theme: ThemeTokens) -> El {
    let options = state.feed_column_options();
    let selected_label = options
        .iter()
        .find(|(filter, _)| filter == &state.feed_column_filter)
        .map_or("All columns", |(_, label)| label.as_str());
    let column_toggle = filter_toggle(
        "feed-column-toggle",
        format!(
            "Column · {}",
            if selected_label == "All columns" {
                "All"
            } else {
                selected_label
            }
        ),
        format!("Column · {selected_label}"),
        state.feed_column_menu_open,
        theme,
    )
    .on_press(|state: &mut State| {
        state.feed_column_menu_open = !state.feed_column_menu_open;
        state.feed_type_menu_open = false;
    });
    let type_toggle = super::ui_feed_type::toggle(state, theme);
    let controls = row()
        .w_full()
        .gap(typography::CONTROL_GAP)
        .child(column_toggle)
        .child(type_toggle);
    let mut toolbar = col()
        .key("feed-filters-toolbar")
        .w_full()
        .gap(typography::CONTROL_GAP)
        .child(controls)
        .child(
            text("Filters apply to loaded articles only.")
                .font(typography::META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    if state.feed_column_menu_open {
        let height = menu_height(options.len());
        let choices = options.into_iter().map(|(filter, label)| {
            let key = match &filter {
                FeedColumnFilter::All => "feed-column-all".to_owned(),
                FeedColumnFilter::Column(id) => format!("feed-column-id-{id}"),
                FeedColumnFilter::Uncategorized => "feed-column-uncategorized".to_owned(),
                FeedColumnFilter::Unknown => "feed-column-unknown".to_owned(),
            };
            let selected = state.feed_column_filter == filter;
            button(
                key,
                label,
                theme,
                ControlSemantics {
                    selected,
                    ..ControlSemantics::interactive()
                },
            )
            .w_full()
            .h(typography::COMPACT_CONTROL_HEIGHT)
            .tab_always(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.select_feed_column(filter.clone()))
        });
        toolbar = toolbar.child(
            col()
                .w_full()
                .h(height)
                .gap(typography::CONTROL_GAP)
                .scroll(ScrollSpec::default())
                .children(choices),
        );
    }
    if let Some(menu) = super::ui_feed_type::menu(state, theme) {
        toolbar = toolbar.child(menu);
    }
    toolbar
}
