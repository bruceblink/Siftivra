use rune::tok::{TextStyle, type_};
use rune::{El, col, el, icon, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::feed::{SourceOption, load_remote_history_snapshot};
use crate::state::{State, Workspace};
use crate::ui_kit::{ControlSemantics, button, icons};

use super::super::source_summary;
use super::status_message;
use super::ui_geometry::WORKSPACE_HEADER_HEIGHT;

const SOURCE_BUTTON_DISPLAY_CHARS: usize = 20;
const SUMMARY_SOURCE_DISPLAY_CHARS: usize = 12;
const NAV_STYLE: TextStyle = TextStyle::new(13.0, 500.0);
const SOURCE_STYLE: TextStyle = TextStyle::new(13.0, 400.0);
const HERO_TITLE_STYLE: TextStyle = TextStyle::new(27.0, 600.0);
const HERO_BODY_STYLE: TextStyle = TextStyle::new(14.0, 400.0);
const STATUS_STYLE: TextStyle = TextStyle::new(12.5, 400.0);

fn bounded_display_label(value: &str, max_chars: usize) -> String {
    let mut chars = value.chars();
    let bounded = chars.by_ref().take(max_chars).collect::<String>();
    if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        bounded
    }
}

pub(super) fn source_button(source: &SourceOption, state: &State, theme: ThemeTokens) -> El {
    let selected = state.selected_source == source.id;
    let source_id = source.id.clone();
    let text_color = theme.text;
    row()
        .key(format!("source-{}", source.id))
        .role("button")
        .label(source_button_label(&source.name, selected))
        .focusable(true)
        .focus_selected(selected)
        .a11y_selected(selected)
        .h(34.0)
        .w_full()
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .fill(if selected { theme.selected } else { theme.card })
        .on_press(move |state: &mut State| state.selected_source = source_id.clone())
        .child(icon(&icons::NEWSPAPER, 14.0).color(theme.accent))
        .child(
            text(bounded_display_label(
                &source.name,
                SOURCE_BUTTON_DISPLAY_CHARS,
            ))
            .font(SOURCE_STYLE)
            .color(text_color)
            .shrink()
            .min_w(0.0)
            .truncate(),
        )
}

fn source_button_label(name: &str, selected: bool) -> String {
    if selected {
        format!("Select source {name} (selected)")
    } else {
        format!("Select source {name}")
    }
}

pub(super) fn workspace_nav_button(
    icon_asset: &'static rune::Icon,
    label: &str,
    active: bool,
    theme: ThemeTokens,
) -> El {
    let display_label = match label {
        "History archive" => "History",
        "Reading list" => "Reading",
        other => other,
    };
    let text_color = theme.text;
    row()
        .key(workspace_nav_key(label))
        .role("button")
        .label(workspace_nav_label(label, active))
        .focusable(true)
        .focus_selected(active)
        .a11y_selected(active)
        .h(38.0)
        .w_full()
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(7.0)
        .fill(if active { theme.selected } else { theme.card })
        .child(icon(icon_asset, 16.0).color(theme.text_secondary))
        .child(
            text(display_label)
                .font(NAV_STYLE)
                .color(text_color)
                .min_w(0.0)
                .wrap_anywhere(),
        )
}

fn workspace_nav_key(label: &str) -> &'static str {
    match label {
        "Feed" => "workspace-feed",
        "Discover" => "workspace-discover",
        "History archive" => "workspace-history",
        "Reading list" => "workspace-reading-list",
        "Hidden" => "workspace-hidden",
        _ => "workspace-unknown",
    }
}

fn workspace_nav_label(label: &str, active: bool) -> String {
    if active {
        format!("Open {label} workspace (selected)")
    } else {
        format!("Open {label} workspace")
    }
}

pub(super) fn workspace_copy(workspace: Workspace) -> (&'static str, &'static str) {
    match workspace {
        Workspace::Feed => ("Today", "Your daily intelligence feed"),
        Workspace::Discover => ("Discover", "Browse the locally validated crawler fixture."),
        Workspace::History => (
            "History archive",
            "Search registered articles with an explicit remote query.",
        ),
        Workspace::ReadingList => ("Reading list", "Saved items stay in this Siftivra profile."),
        Workspace::Hidden => (
            "Hidden items",
            "Restore hidden rows when you are ready to read them.",
        ),
    }
}

pub(super) fn refresh_action(state: &State, theme: ThemeTokens) -> El {
    if state.workspace == Workspace::History {
        return button(
            "history-search",
            "Search history",
            theme,
            ControlSemantics::interactive(),
        )
        .label("Search remote history (explicit opt-in)")
        .w(152.0)
        .h(34.0)
        .on_press(|state: &mut State| {
            let query = state.history_query.text.clone();
            state.begin_history_refresh_with_snapshot(query, load_remote_history_snapshot);
        });
    }
    let enabled = matches!(state.workspace, Workspace::Feed | Workspace::Discover);
    let semantics = refresh_control_semantics(state.workspace);
    let label = if state.workspace == Workspace::Discover {
        "Reload crawler fixture"
    } else if enabled {
        "Refresh local fixture"
    } else {
        "Refresh unavailable"
    };
    let refresh_button = button("refresh", "Refresh", theme, semantics)
        .label(label)
        .w(108.0)
        .h(34.0);
    if enabled {
        refresh_button.on_press(|state: &mut State| {
            if state.workspace == Workspace::Discover {
                state.discover_fixture();
            } else {
                state.refresh_fixture();
            }
        })
    } else {
        refresh_button
    }
}

fn refresh_control_semantics(workspace: Workspace) -> ControlSemantics {
    if matches!(workspace, Workspace::Feed | Workspace::Discover) {
        ControlSemantics::interactive()
    } else {
        ControlSemantics {
            focusable: false,
            disabled: true,
            selected: false,
            pressed: false,
            loading: false,
        }
    }
}

pub(super) fn hero_panel(
    state: &State,
    visible_count: usize,
    theme: ThemeTokens,
    stack_rows: bool,
) -> El {
    let (title, description) = workspace_copy(state.workspace);
    let title_style = if stack_rows {
        TextStyle::new(24.0, 600.0)
    } else {
        HERO_TITLE_STYLE
    };
    let heading = row()
        .key("workspace-heading")
        .w_full()
        .h(WORKSPACE_HEADER_HEIGHT)
        .px(10.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(
            text(title)
                .font(title_style)
                .color(theme.text)
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
        .child(refresh_action(state, theme));
    let status_label = bounded_status_label(state);
    let status = row()
        .key(
            if matches!(state.workspace, Workspace::Feed | Workspace::Discover) {
                "feed-toolbar"
            } else {
                "feed-status"
            },
        )
        .w_full()
        .min_w(0.0)
        .child(
            text(format!("{visible_count} visible · {status_label}"))
                .font(STATUS_STYLE)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    col()
        .key("workspace-hero")
        .w_full()
        .gap(0.0)
        .radius(0.0)
        .border(0.0, theme.separator)
        .fill(theme.bg)
        .child(heading)
        .child(
            col()
                .key("workspace-hero-summary")
                .w_full()
                .px(10.0)
                .pt(9.0)
                .pb(4.0)
                .gap(6.0)
                .child(
                    text(description)
                        .font(HERO_BODY_STYLE)
                        .color(theme.text_secondary)
                        .min_w(0.0)
                        .wrap_anywhere(),
                )
                .child(status),
        )
}

fn bounded_status_label(state: &State) -> String {
    const MAX_STATUS_CHARS: usize = 40;
    let label = match (&state.workspace, &state.status) {
        (Workspace::Feed, crate::feed::FeedStatus::Idle) => {
            "Offline · No service connected".to_owned()
        }
        (Workspace::Feed, crate::feed::FeedStatus::Refreshed) => {
            "Sample articles loaded".to_owned()
        }
        _ => status_message(state),
    };
    let mut chars = label.chars();
    let bounded = chars.by_ref().take(MAX_STATUS_CHARS).collect::<String>();
    if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        label
    }
}

pub(super) fn history_event_panel(state: &State, theme: ThemeTokens) -> El {
    let mut panel = col()
        .key("history-event-detail")
        .w_full()
        .shrink()
        .min_w(200.0)
        .padding(16.0)
        .gap(10.0)
        .radius(16.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Registered event").font(type_::BODY).color(theme.text));
    let Some(event_id) = state.history_event_id() else {
        return panel.child(text("Select a result to load its event.").color(theme.text_secondary));
    };
    panel = panel.child(text(format!("Event · {event_id}")).color(theme.accent));
    if let Some(error) = &state.history_event_error {
        panel = panel.child(
            text(format!("Error · {error}"))
                .key("history-event-error")
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    if state.history_event_items().is_empty() && state.history_event_busy() {
        return panel.child(
            text("Loading event page…")
                .key("history-event-loading")
                .color(theme.text_secondary),
        );
    }
    if state.history_event_reload_required && state.history_event_busy() {
        panel = panel.child(
            text("Reloading event from the current registration…")
                .key("history-event-reloading")
                .color(theme.text_secondary),
        );
    }
    if let Some((first, last, total)) = state.history_event_visible_range()
        && total > state.history_event_visible_items().len()
    {
        panel = panel.child(
            text(format!("Loaded articles {first}–{last} of {total}"))
                .key("history-event-range")
                .font(STATUS_STYLE)
                .color(theme.text_secondary),
        );
    }
    for item in state.history_event_visible_items() {
        panel = panel.child(history_event_row(item, theme));
    }
    if let Some(navigation) = history_event_navigation(state, theme) {
        panel = panel.child(navigation);
    }
    if state.history_event_reload_required && !state.history_event_busy() {
        panel = panel.child(history_event_reload_action(theme));
    } else if state.history_event_can_load_next() && !state.history_event_has_next() {
        panel = panel.child(history_event_load_next_action(theme));
    }
    panel
}

fn history_event_row(item: &FeedItem, theme: ThemeTokens) -> El {
    col()
        .key(format!("history-event-row-{}", item.id))
        .w_full()
        .gap(2.0)
        .padding(7.0)
        .radius(8.0)
        .fill(theme.bg)
        .child(text(item.title.clone()).color(theme.text).wrap_anywhere())
        .child(
            text(format!("{} · {}", item.published_at, item.id))
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
}

fn history_event_navigation(state: &State, theme: ThemeTokens) -> Option<El> {
    if !state.history_event_has_previous() && !state.history_event_has_next() {
        return None;
    }
    let mut navigation = row()
        .key("history-event-loaded-navigation")
        .w_full()
        .gap(8.0);
    if state.history_event_has_previous() {
        navigation = navigation.child(
            el().key("history-event-previous-loaded")
                .role("button")
                .label("Show previous loaded registered event articles")
                .focusable(true)
                .press_on_return()
                .tab_always(true)
                .h(34.0)
                .grow(1.0)
                .center()
                .radius(8.0)
                .fill(theme.bg)
                .hover_fill(theme.hover)
                .press_fill(theme.press)
                .focus_ring(2.0, 2.0, theme.focus)
                .on_press(|state: &mut State| state.history_event_show_previous())
                .child(text("Previous articles").color(theme.text)),
        );
    }
    if state.history_event_has_next() {
        navigation = navigation.child(
            el().key("history-event-next-loaded")
                .role("button")
                .label("Show next loaded registered event articles")
                .focusable(true)
                .press_on_return()
                .tab_always(true)
                .h(34.0)
                .grow(1.0)
                .center()
                .radius(8.0)
                .fill(theme.bg)
                .hover_fill(theme.hover)
                .press_fill(theme.press)
                .focus_ring(2.0, 2.0, theme.focus)
                .on_press(|state: &mut State| state.history_event_show_next())
                .child(text("Next articles").color(theme.text)),
        );
    }
    Some(navigation)
}

fn history_event_reload_action(theme: ThemeTokens) -> El {
    el().key("history-event-reload")
        .role("button")
        .label("Reload registered event detail")
        .focusable(true)
        .press_on_return()
        .tab_always(true)
        .h(34.0)
        .w_full()
        .center()
        .radius(8.0)
        .fill(theme.bg)
        .hover_fill(theme.hover)
        .press_fill(theme.press)
        .focus_ring(2.0, 2.0, theme.focus)
        .on_press(|state: &mut State| state.reload_history_event())
        .child(text("Reload event detail").color(theme.text))
}

fn history_event_load_next_action(theme: ThemeTokens) -> El {
    el().key("history-event-next")
        .role("button")
        .label("Load next registered event page")
        .focusable(true)
        .press_on_return()
        .tab_always(true)
        .h(34.0)
        .w_full()
        .center()
        .radius(8.0)
        .fill(theme.bg)
        .hover_fill(theme.hover)
        .press_fill(theme.press)
        .focus_ring(2.0, 2.0, theme.focus)
        .on_press(|state: &mut State| state.load_next_history_event())
        .child(text("Load next page").color(theme.text))
}

pub(super) fn summary_panel(items: &[FeedItem], theme: ThemeTokens) -> El {
    let summaries = source_summary(items)
        .into_iter()
        .take(6)
        .collect::<Vec<_>>();
    let mut panel = col()
        .key("source-summary")
        .grow(1.0)
        .min_w(0.0)
        .shrink()
        .min_h(68.0)
        .padding(10.0)
        .gap(5.0)
        .radius(10.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row().w_full().center_y().justify_between().children([
                text("Sources").font(type_::LABEL).color(theme.text),
                text(format!("{} visible", items.len()))
                    .font(STATUS_STYLE)
                    .color(theme.text_secondary),
            ]),
        );
    if summaries.is_empty() {
        return panel.child(
            text("No sources yet")
                .font(STATUS_STYLE)
                .color(theme.text_secondary),
        );
    }
    for source_pair in summaries.chunks(2) {
        let sources = source_pair.iter().map(|(source, count)| {
            text(format!(
                "{} · {count}",
                bounded_display_label(source, SUMMARY_SOURCE_DISPLAY_CHARS)
            ))
            .label(format!("{source} · {count}"))
            .grow(1.0)
            .min_w(0.0)
            .font(STATUS_STYLE)
            .color(theme.text_secondary)
            .wrap_anywhere()
        });
        panel = panel.child(row().w_full().gap(8.0).children(sources));
    }
    panel
}

pub(super) fn reading_summary(items: &[FeedItem], state: &State, theme: ThemeTokens) -> El {
    let mut counts = [("Saved", 0_usize), ("Read", 0_usize), ("Hidden", 0_usize)];
    for item in items {
        match state.reading_status(&item.id) {
            ReadingStatus::Saved => counts[0].1 += 1,
            ReadingStatus::Read => counts[1].1 += 1,
            ReadingStatus::Hidden => counts[2].1 += 1,
            ReadingStatus::Unread => {}
        }
    }
    let metrics = counts.into_iter().map(|(label, count)| {
        text(format!("{label} {count}"))
            .font(STATUS_STYLE)
            .color(theme.text_secondary)
            .wrap_anywhere()
    });
    col()
        .key("reading-summary")
        .grow(1.0)
        .min_w(0.0)
        .shrink()
        .min_h(68.0)
        .padding(10.0)
        .gap(5.0)
        .radius(10.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Reading").font(type_::LABEL).color(theme.text))
        .child(row().w_full().gap(8.0).children(metrics))
}

#[cfg(test)]
mod tests {
    use super::{
        bounded_display_label, refresh_control_semantics, source_button_label, workspace_nav_key,
        workspace_nav_label,
    };
    use crate::state::Workspace;

    #[test]
    fn refresh_is_interactive_only_in_feed_workspace() {
        assert!(refresh_control_semantics(Workspace::Feed).accepts_activation());
        assert!(refresh_control_semantics(Workspace::Discover).accepts_activation());
        assert!(!refresh_control_semantics(Workspace::ReadingList).accepts_activation());
        assert!(!refresh_control_semantics(Workspace::Hidden).accepts_activation());
    }

    #[test]
    fn feed_workspace_copy_has_one_title_line_before_the_description() {
        let (title, description) = super::workspace_copy(Workspace::Feed);

        assert_eq!(title, "Today");
        assert_eq!(description, "Your daily intelligence feed");
    }

    #[test]
    fn workspace_navigation_has_stable_keys_and_selected_labels() {
        let entries = [
            ("Feed", "workspace-feed"),
            ("Discover", "workspace-discover"),
            ("History archive", "workspace-history"),
            ("Reading list", "workspace-reading-list"),
            ("Hidden", "workspace-hidden"),
        ];
        for (label, key) in entries {
            assert_eq!(workspace_nav_key(label), key);
            assert_eq!(
                workspace_nav_label(label, false),
                format!("Open {label} workspace")
            );
            assert_eq!(
                workspace_nav_label(label, true),
                format!("Open {label} workspace (selected)")
            );
        }
    }

    #[test]
    fn source_buttons_announce_selection_without_truncating_the_name() {
        assert_eq!(
            source_button_label("Rust Blog Inside Rust", false),
            "Select source Rust Blog Inside Rust"
        );
        assert_eq!(
            source_button_label("Rust Blog Inside Rust", true),
            "Select source Rust Blog Inside Rust (selected)"
        );
    }

    #[test]
    fn display_labels_are_bounded_without_changing_accessible_source_names() {
        assert_eq!(bounded_display_label("short", 10), "short");
        assert_eq!(bounded_display_label("abcdefghijklmnop", 8), "abcdefgh…");
        assert_eq!(bounded_display_label("研究資料", 3), "研究資…");
    }
}
