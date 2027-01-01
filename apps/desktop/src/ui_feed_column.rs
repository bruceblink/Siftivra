use rune::tok::TextStyle;
use rune::{El, ScrollSpec, col, row, text, tok};

use crate::design_system::ThemeTokens;
use crate::state::{FeedColumnFilter, State};
use crate::ui_kit::{ControlSemantics, button};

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
        .h(34.0)
        .px(8.0)
        .center()
        .radius(theme.radius.control)
        .border(1.0, theme.control_border)
        .fill(if open { theme.selected } else { theme.surface })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(
            text(visible)
                .font(TextStyle::new(13.0, 500.0))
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
        .gap(4.0)
        .child(column_toggle)
        .child(type_toggle);
    let mut toolbar = col()
        .key("feed-filters-toolbar")
        .w_full()
        .gap(4.0)
        .child(controls)
        .child(
            text("Filters apply to loaded articles only.")
                .font(tok::type_::LABEL)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    if state.feed_column_menu_open {
        let height = (options.len() as f32 * 36.0).min(180.0);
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
            .h(32.0)
            .tab_always(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.select_feed_column(filter.clone()))
        });
        toolbar = toolbar.child(
            col()
                .w_full()
                .h(height)
                .gap(4.0)
                .scroll(ScrollSpec::default())
                .children(choices),
        );
    }
    if let Some(menu) = super::ui_feed_type::menu(state, theme) {
        toolbar = toolbar.child(menu);
    }
    toolbar
}
