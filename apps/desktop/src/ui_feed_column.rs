use rune::{El, ScrollSpec, col, text, tok};

use crate::design_system::ThemeTokens;
use crate::state::{FeedColumnFilter, State};
use crate::ui_kit::{ControlSemantics, button};

/// The choices filter the loaded snapshot and never start a request.
pub(super) fn toolbar(state: &State, theme: ThemeTokens) -> El {
    let options = state.feed_column_options();
    let selected_label = options
        .iter()
        .find(|(filter, _)| filter == &state.feed_column_filter)
        .map_or("All columns", |(_, label)| label.as_str());
    let toggle = button(
        "feed-column-toggle",
        format!("Column · {selected_label}"),
        theme,
        ControlSemantics {
            pressed: state.feed_column_menu_open,
            ..ControlSemantics::interactive()
        },
    )
    .w_full()
    .h(34.0)
    .tab_always(true)
    .press_on_return()
    .on_press(|state: &mut State| state.feed_column_menu_open = !state.feed_column_menu_open);
    let mut toolbar = col()
        .key("feed-column-toolbar")
        .w_full()
        .gap(4.0)
        .child(toggle)
        .child(
            text("Columns filter loaded articles only.")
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
    toolbar
}
