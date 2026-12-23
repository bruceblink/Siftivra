use rune::tok::{TextStyle, type_};
use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::feed::{SourceOption, load_remote_history_snapshot};
use crate::state::{State, Workspace};
use crate::ui_kit::{ControlSemantics, button};

use super::super::source_summary;
use super::status_message;

const SOURCE_BUTTON_DISPLAY_CHARS: usize = 20;
const SUMMARY_DISPLAY_CHARS: usize = 28;
const BRAND_STYLE: TextStyle = TextStyle::new(32.0, 700.0);
const NAV_STYLE: TextStyle = TextStyle::new(17.0, 500.0);
const SECTION_STYLE: TextStyle = TextStyle::new(13.0, 600.0);
const SOURCE_STYLE: TextStyle = TextStyle::new(15.0, 400.0);
const HERO_TITLE_STYLE: TextStyle = TextStyle::new(34.0, 600.0);
const HERO_BODY_STYLE: TextStyle = TextStyle::new(18.0, 400.0);
const TAB_STYLE: TextStyle = TextStyle::new(16.0, 500.0);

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
        .center_y()
        .radius(7.0)
        .fill(if selected { theme.selected } else { theme.card })
        .on_press(move |state: &mut State| state.selected_source = source_id.clone())
        .child(text("●").color(theme.accent))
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
    icon: &str,
    label: &str,
    active: bool,
    theme: ThemeTokens,
) -> El {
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
        .px(10.0)
        .center_y()
        .radius(7.0)
        .fill(if active { theme.selected } else { theme.card })
        .child(
            text(format!("{icon}  {label}"))
                .font(NAV_STYLE)
                .color(text_color)
                .shrink()
                .min_w(0.0)
                .truncate(),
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

pub(super) fn pill(label: impl Into<String>, active: bool, theme: ThemeTokens) -> El {
    let text_color = theme.text;
    row()
        .h(28.0)
        .px(10.0)
        .center_y()
        .radius(999.0)
        .fill(if active { theme.selected } else { theme.bg })
        .child(text(label.into()).font(TAB_STYLE).color(text_color))
}

pub(super) fn workspace_copy(workspace: Workspace) -> (&'static str, &'static str, &'static str) {
    match workspace {
        Workspace::Feed => ("Today", "", "Your daily intelligence feed"),
        Workspace::Discover => (
            "Discover",
            "WORKSPACE / DISCOVER",
            "Browse the locally validated crawler fixture.",
        ),
        Workspace::History => (
            "History archive",
            "WORKSPACE / ARCHIVE",
            "Search registered articles with an explicit remote query.",
        ),
        Workspace::ReadingList => (
            "Reading list",
            "WORKSPACE / LIBRARY",
            "Saved items stay in this Siftivra profile.",
        ),
        Workspace::Hidden => (
            "Hidden items",
            "WORKSPACE / LIBRARY",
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
    let refresh_button = button("refresh", "↻ Refresh", theme, semantics).label(label);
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
    let (title, eyebrow, description) = workspace_copy(state.workspace);
    let mut title_block = col().gap(2.0).shrink().min_w(0.0);
    if !eyebrow.is_empty() {
        title_block = title_block.child(
            text(eyebrow)
                .font(SECTION_STYLE)
                .color(theme.text_secondary),
        );
    }
    let title_block = title_block
        .child(text(title).font(HERO_TITLE_STYLE).color(theme.text))
        .child(
            text(description)
                .font(HERO_BODY_STYLE)
                .color(theme.text_secondary)
                .w_full()
                .shrink()
                .min_w(0.0)
                .wrap_anywhere(),
        );
    let heading = if stack_rows {
        col()
            .w_full()
            .gap(10.0)
            .child(title_block)
            .child(refresh_action(state, theme).w_full())
    } else {
        row()
            .w_full()
            .gap(10.0)
            .child(title_block.grow(1.0).shrink().min_w(0.0))
            .child(refresh_action(state, theme))
    };
    let status_label = bounded_status_label(state);
    let tabs = row().gap(5.0).children([
        pill("All", true, theme),
        pill("Unread", false, theme),
        pill("Latest", false, theme),
    ]);
    let status = pill(
        format!("{visible_count} visible · {status_label}"),
        false,
        theme,
    );
    let status_pills_key = if matches!(state.workspace, Workspace::Feed | Workspace::Discover) {
        "feed-toolbar"
    } else {
        "feed-status"
    };
    let status_pills = if stack_rows {
        col()
            .key(status_pills_key)
            .w_full()
            .gap(5.0)
            .child(tabs.w_full())
            .child(status)
    } else {
        row()
            .key(status_pills_key)
            .w_full()
            .gap(5.0)
            .children([tabs, status])
    };
    col()
        .key("workspace-hero")
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(0.0)
        .border(0.0, theme.separator)
        .fill(theme.bg)
        .child(heading)
        .child(status_pills)
}

fn bounded_status_label(state: &State) -> String {
    const MAX_STATUS_CHARS: usize = 40;
    let label = status_message(state);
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
        panel = panel.child(text(format!("Error · {error}")).color(theme.text_secondary));
    }
    if state.history_event_items().is_empty() && state.history_event_busy() {
        return panel.child(text("Loading event page…").color(theme.text_secondary));
    }
    for item in state.history_event_items().iter().take(4) {
        panel = panel.child(
            col()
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
                ),
        );
    }
    if state.history_event_can_load_next() {
        panel = panel.child(
            el().key("history-event-next")
                .role("button")
                .label("Load next registered event page")
                .focusable(true)
                .h(34.0)
                .w_full()
                .center()
                .radius(8.0)
                .fill(theme.bg)
                .on_press(|state: &mut State| state.load_next_history_event())
                .child(text("Load next page").color(theme.text)),
        );
    }
    panel
}

fn summary_row(label: String, count: usize, theme: ThemeTokens) -> El {
    let display = bounded_display_label(&format!("{label} · {count}"), SUMMARY_DISPLAY_CHARS);
    row()
        .w_full()
        .h(40.0)
        .px(12.0)
        .center_y()
        .radius(10.0)
        .fill(theme.bg)
        .child(text(display).color(theme.text).wrap_anywhere())
}

pub(super) fn summary_panel(items: &[FeedItem], theme: ThemeTokens) -> El {
    let summaries = source_summary(items);
    let mut panel = col()
        .key("source-summary")
        .w_full()
        .shrink()
        .min_w(200.0)
        .padding(16.0)
        .gap(10.0)
        .radius(16.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row().w_full().gap(6.0).children([
                text("Source distribution")
                    .font(type_::BODY)
                    .color(theme.text),
                text(format!("{} visible", items.len())).color(theme.text_secondary),
            ]),
        );
    if summaries.is_empty() {
        return panel.child(text("No sources yet").color(theme.text_secondary));
    }
    for (source, count) in summaries.into_iter().take(6) {
        panel = panel.child(summary_row(source, count, theme));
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
    col()
        .key("reading-summary")
        .w_full()
        .shrink()
        .min_w(200.0)
        .padding(16.0)
        .gap(10.0)
        .radius(16.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Reading state").font(type_::BODY).color(theme.text))
        .children(
            counts
                .into_iter()
                .map(|(label, count)| summary_row(label.to_owned(), count, theme)),
        )
}

pub(super) fn brand(theme: ThemeTokens) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(text("Siftivra").font(BRAND_STYLE).color(theme.text))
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
        let (title, eyebrow, description) = super::workspace_copy(Workspace::Feed);

        assert_eq!(title, "Today");
        assert!(eyebrow.is_empty());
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
