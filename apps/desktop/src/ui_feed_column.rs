use rune::{El, ScrollSpec, col, row, text, tok};

use crate::design_system::ThemeTokens;
use crate::state::{FeedColumnFilter, State};
use crate::ui_kit::{ControlSemantics, button};

/// Group the two local filters and keep their menus below the controls.
pub(super) fn toolbar(state: &State, theme: ThemeTokens, stack_rows: bool) -> El {
    let options = state.feed_column_options();
    let selected_label = options
        .iter()
        .find(|(filter, _)| filter == &state.feed_column_filter)
        .map_or("All columns", |(_, label)| label.as_str());
    let column_toggle = button(
        "feed-column-toggle",
        format!("Column · {selected_label}"),
        theme,
        ControlSemantics {
            pressed: state.feed_column_menu_open,
            ..ControlSemantics::interactive()
        },
    )
    .h(34.0)
    .tab_always(true)
    .press_on_return()
    .on_press(|state: &mut State| {
        state.feed_column_menu_open = !state.feed_column_menu_open;
        state.feed_type_menu_open = false;
    });
    let type_toggle = super::ui_feed_type::toggle(state, theme);
    let controls = if stack_rows {
        col()
            .w_full()
            .gap(4.0)
            .child(column_toggle.w_full())
            .child(type_toggle.w_full())
    } else {
        row()
            .w_full()
            .gap(6.0)
            .child(column_toggle.grow(1.0).shrink().min_w(0.0))
            .child(type_toggle.grow(1.0).shrink().min_w(0.0))
    };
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
