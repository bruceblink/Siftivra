use rune::tok::type_;
use rune::{El, col, row, text};
use siftivra_core::feed::FeedItem;

use crate::design_system::ThemeTokens;
use crate::state::State;
use crate::ui_kit::{inspector_action, inspector_card};

const EVENT_META: rune::tok::TextStyle = rune::tok::TextStyle::new(12.0, 400.0);
const EVENT_STATUS: rune::tok::TextStyle = rune::tok::TextStyle::new(12.5, 400.0);

pub(super) fn history_event_panel(state: &State, theme: ThemeTokens) -> El {
    let mut panel = inspector_card("history-event-detail", theme).child(
        text("Registered event")
            .font(type_::LABEL)
            .color(theme.text),
    );
    let Some(event_id) = state.history_event_id() else {
        return panel.child(
            text("Select a result to load its event.")
                .font(EVENT_META)
                .color(theme.text_secondary),
        );
    };

    panel = panel.child(
        text(format!("Event · {event_id}"))
            .font(EVENT_META)
            .color(theme.accent),
    );
    if state.history_event_dropped_rows > 0 {
        let warning = format!(
            "Skipped {} invalid event article row(s).",
            state.history_event_dropped_rows
        );
        panel = panel.child(
            col()
                .key("history-event-skipped-rows")
                .role("status")
                .label(warning.clone())
                .child(
                    text(warning)
                        .font(EVENT_META)
                        .color(theme.warning)
                        .wrap_anywhere(),
                ),
        );
    }
    if let Some(error) = &state.history_event_error {
        panel = panel.child(
            text(format!("Error · {error}"))
                .key("history-event-error")
                .font(EVENT_META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    if state.history_event_items().is_empty() && state.history_event_busy() {
        return panel.child(
            text("Loading event page…")
                .key("history-event-loading")
                .font(EVENT_META)
                .color(theme.text_secondary),
        );
    }
    if state.history_event_reload_required && state.history_event_busy() {
        panel = panel.child(
            text("Reloading event from the current registration…")
                .key("history-event-reloading")
                .font(EVENT_META)
                .color(theme.text_secondary),
        );
    }
    if let Some((first, last, total)) = state.history_event_visible_range()
        && total > state.history_event_visible_items().len()
    {
        panel = panel.child(
            text(format!("Loaded articles {first}–{last} of {total}"))
                .key("history-event-range")
                .font(EVENT_STATUS)
                .color(theme.text_secondary),
        );
    }
    let visible = state.history_event_visible_items();
    for (index, item) in visible.iter().enumerate() {
        panel = panel.child(history_event_row(
            item,
            index + 1 < visible.len(),
            state,
            theme,
        ));
    }
    if let Some(actions) = history_event_actions(state, theme) {
        panel = panel.child(actions);
    }
    panel
}

fn history_event_row(
    item: &FeedItem,
    has_following: bool,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let id = item.id.clone();
    let scope = state.reading_scope.clone();
    let row = col()
        .key(format!("history-event-row-{}", item.id))
        .role("article")
        .focusable(true)
        .on_press(move |state: &mut State| state.select_event_article(id.clone(), &scope))
        .w_full()
        .min_w(0.0)
        .gap(2.0)
        .py(theme.spacing.sm)
        .child(
            text(item.title.clone())
                .font(EVENT_META)
                .color(theme.text)
                .wrap_anywhere(),
        )
        .child(
            text(format!(
                "{} · {} · {:?}",
                crate::display_time::published(&item.published_at),
                item.id,
                state.article_reading_status(item)
            ))
            .font(EVENT_META)
            .color(theme.text_secondary)
            .wrap_anywhere(),
        );
    if has_following {
        row.border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
    } else {
        row
    }
}

fn history_event_actions(state: &State, theme: ThemeTokens) -> Option<El> {
    let mut actions = Vec::new();
    if state.history_event_has_previous() {
        actions.push(
            inspector_action(
                "history-event-previous-loaded",
                "Show previous loaded registered event articles",
                "Previous articles",
                None,
                false,
                true,
                theme,
            )
            .on_press(|state: &mut State| state.history_event_show_previous()),
        );
    }
    if state.history_event_has_next() {
        actions.push(
            inspector_action(
                "history-event-next-loaded",
                "Show next loaded registered event articles",
                "Next articles",
                None,
                false,
                true,
                theme,
            )
            .on_press(|state: &mut State| state.history_event_show_next()),
        );
    }
    if state.history_event_reload_required && !state.history_event_busy() {
        actions.push(
            inspector_action(
                "history-event-reload",
                "Reload registered event detail",
                "Reload event",
                None,
                false,
                true,
                theme,
            )
            .on_press(|state: &mut State| state.reload_history_event()),
        );
    } else if state.history_event_can_load_next() && !state.history_event_has_next() {
        actions.push(
            inspector_action(
                "history-event-next",
                "Load next registered event page",
                "Load next page",
                None,
                false,
                true,
                theme,
            )
            .on_press(|state: &mut State| state.load_next_history_event()),
        );
    }
    (!actions.is_empty()).then(|| {
        row()
            .key("history-event-actions")
            .w_full()
            .gap(theme.spacing.xs)
            .children(actions)
    })
}

#[cfg(test)]
mod tests {
    use super::{State, ThemeTokens, history_event_row};
    use rune::{Cx, Env, Runtime};
    use siftivra_core::feed::FeedItem;

    #[test]
    fn event_row_displays_local_time_and_preserves_source() {
        fn view(state: &State, _: &mut Cx<State>) -> rune::El {
            history_event_row(
                &state.feed_items[0],
                false,
                state,
                ThemeTokens::for_mode(state.appearance),
            )
        }
        let item = FeedItem::new(
            "event-article",
            "Synthetic article",
            "https://example.test/event",
            "2026-12-20T02:45:00Z",
            "fixture",
        );
        let state = State {
            feed_items: vec![item],
            ..State::default()
        };
        let mut runtime = Runtime::new(state, view, (640.0, 180.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let expected = format!(
            "{} · event-article · Unread",
            crate::display_time::published("2026-12-20T02:45:00Z")
        );
        assert!(
            runtime
                .elements()
                .iter()
                .any(|element| element.text.as_deref() == Some(expected.as_str()))
        );
        assert_eq!(
            runtime.state.feed_items[0].published_at,
            "2026-12-20T02:45:00Z"
        );
    }
}
