use rune::tok::type_;
use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::feed::{SourceOption, load_remote_history_snapshot, safe_external_url};
use crate::state::{State, Workspace};
use crate::ui_kit::{ControlSemantics, button, icon_button};

use super::super::source_summary;

const SOURCE_BUTTON_DISPLAY_CHARS: usize = 20;
const SUMMARY_DISPLAY_CHARS: usize = 28;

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
    let text_color = if selected {
        theme.accent_text
    } else {
        theme.text
    };
    row()
        .key(format!("source-{}", source.id))
        .role("button")
        .label(format!("Select source {}", source.name))
        .focusable(true)
        .focus_selected(false)
        .h(46.0)
        .w_full()
        .px(14.0)
        .center_y()
        .radius(12.0)
        .fill(if selected { theme.accent } else { theme.bg })
        .on_press(move |state: &mut State| state.selected_source = source_id.clone())
        .child(
            text(bounded_display_label(&source.name, SOURCE_BUTTON_DISPLAY_CHARS))
                .color(text_color)
                .wrap_anywhere(),
        )
}

pub(super) fn workspace_nav_button(
    icon: &str,
    label: &str,
    active: bool,
    theme: ThemeTokens,
) -> El {
    let text_color = if active {
        theme.accent_text
    } else {
        theme.text
    };
    row()
        .key(workspace_nav_key(label))
        .role("button")
        .label(workspace_nav_label(label, active))
        .focusable(true)
        .focus_selected(active)
        .a11y_selected(active)
        .h(50.0)
        .w_full()
        .px(14.0)
        .center_y()
        .radius(12.0)
        .fill(if active { theme.accent } else { theme.card })
        .child(text(format!("{icon}  {label}")).color(text_color))
}

fn workspace_nav_key(label: &str) -> &'static str {
    match label {
        "Feed" => "workspace-feed",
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
    let text_color = if active {
        theme.accent_text
    } else {
        theme.text
    };
    row()
        .h(28.0)
        .px(10.0)
        .center_y()
        .radius(999.0)
        .fill(if active { theme.accent } else { theme.bg })
        .child(text(label.into()).color(text_color))
}

pub(super) fn workspace_copy(workspace: Workspace) -> (&'static str, &'static str, &'static str) {
    match workspace {
        Workspace::Feed => (
            "Unified Feed",
            "WORKSPACE / LIVE DISCOVERY",
            "One list for sources, time and reading actions.",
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
    let enabled = state.workspace == Workspace::Feed;
    let semantics = refresh_control_semantics(state.workspace);
    let label = if enabled {
        "Refresh local fixture"
    } else {
        "Refresh unavailable"
    };
    let refresh_button = button("refresh", "↻ Refresh", theme, semantics).label(label);
    if enabled {
        refresh_button.on_press(|state: &mut State| state.refresh_fixture())
    } else {
        refresh_button
    }
}

fn refresh_control_semantics(workspace: Workspace) -> ControlSemantics {
    if workspace == Workspace::Feed {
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
    compact_width: bool,
) -> El {
    let (title, eyebrow, description) = workspace_copy(state.workspace);
    let title_block = col()
        .gap(2.0)
        .child(text(eyebrow).color(theme.accent))
        .child(text(title).font(type_::TITLE).color(theme.text))
        .child(text(description).color(theme.text_secondary));
    let heading = if compact_width {
        col()
            .w_full()
            .gap(10.0)
            .child(title_block)
            .child(refresh_action(state, theme).w_full())
    } else {
        row()
            .w_full()
            .gap(10.0)
            .child(title_block.grow(1.0))
            .child(refresh_action(state, theme))
    };
    let status_label = bounded_status_label(state);
    let status_pills = if compact_width {
        col().w_full().gap(6.0).children([
            pill("● Read-only mode", true, theme),
            pill(format!("{visible_count} visible"), false, theme),
            pill(status_label, false, theme),
        ])
    } else {
        row().w_full().gap(6.0).children([
            pill("● Read-only mode", true, theme),
            pill(format!("{visible_count} visible"), false, theme),
            pill(status_label, false, theme),
        ])
    };
    col()
        .key("workspace-hero")
        .w_full()
        .padding(20.0)
        .gap(10.0)
        .radius(16.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(heading)
        .child(status_pills)
}

fn bounded_status_label(state: &State) -> String {
    const MAX_STATUS_CHARS: usize = 40;
    let label = state.status.label();
    let mut chars = label.chars();
    let bounded = chars.by_ref().take(MAX_STATUS_CHARS).collect::<String>();
    if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        label
    }
}

fn detail_reading_action_state(
    action: &str,
    current: ReadingStatus,
) -> (ReadingStatus, &'static str, &'static str, bool) {
    match action {
        "save" if current == ReadingStatus::Saved => {
            (ReadingStatus::Unread, "Unsave article", "★", true)
        }
        "save" => (ReadingStatus::Saved, "Save article", "☆", false),
        "read" if current == ReadingStatus::Read => {
            (ReadingStatus::Unread, "Mark unread", "✓", true)
        }
        "read" => (ReadingStatus::Read, "Mark read", "✓", false),
        "hide" if current == ReadingStatus::Hidden => {
            (ReadingStatus::Unread, "Unhide article", "×", true)
        }
        "hide" => (ReadingStatus::Hidden, "Hide article", "×", false),
        _ => (ReadingStatus::Unread, "Reading action unavailable", "·", false),
    }
}

fn detail_reading_action(
    item_id: &str,
    action: &str,
    current: ReadingStatus,
    theme: ThemeTokens,
) -> El {
    let (next_status, label, display, selected) = detail_reading_action_state(action, current);
    let item_id = item_id.to_owned();
    icon_button(
        format!("detail-reading-{action}"),
        display,
        label,
        theme,
        ControlSemantics {
            selected,
            ..ControlSemantics::interactive()
        },
    )
    .on_press(move |state: &mut State| {
        state.set_reading_status(&item_id, next_status);
    })
}

pub(super) fn detail_panel(
    selected_item: Option<&FeedItem>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let mut panel = col()
        .key("article-detail")
        .w(286.0)
        .shrink()
        .min_w(200.0)
        .padding(16.0)
        .gap(10.0)
        .radius(16.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(row().w_full().children([
            text("Article detail").font(type_::BODY).color(theme.text),
            text(" ").color(theme.text_secondary),
        ]));
    let Some(item) = selected_item else {
        return panel.child(
            col()
                .key("detail-empty")
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .radius(10.0)
                .border(1.0, theme.separator)
                .fill(theme.card)
                .child(text("Select an article").color(theme.text))
                .child(
                    text("Use Up or Down to inspect source, time and reading actions.")
                        .color(theme.text_secondary)
                        .wrap_anywhere(),
                ),
        );
    };
    let source_names = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let status = state.reading_status(&item.id);
    let status_label = match status {
        ReadingStatus::Unread => "Unread",
        ReadingStatus::Read => "Read",
        ReadingStatus::Saved => "Saved",
        ReadingStatus::Hidden => "Hidden",
    };
    panel = panel
        .child(
            text(format!("Source · {source_names}"))
                .color(theme.accent)
                .wrap_anywhere(),
        )
        .child(
            text(item.title.clone())
                .font(type_::BODY)
                .color(theme.text)
                .wrap_anywhere(),
        )
        .child(
            text("Selected · ready to open")
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            text(format!("Published · {}", item.published_at))
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            text(format!("Article ID · {}", item.id))
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            text(format!("Status · {status_label}"))
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    let item_id = item.id.clone();
    panel = panel.child(
        row()
            .key("article-reading-toolbar")
            .role("toolbar")
            .label("Reading actions")
            .focusable(false)
            .w_full()
            .gap(6.0)
            .children([
                detail_reading_action(&item_id, "save", status, theme),
                detail_reading_action(&item_id, "read", status, theme),
                detail_reading_action(&item_id, "hide", status, theme),
            ]),
    );
    if state.workspace == Workspace::History {
        if state.history_event_id_for_article(&item.id).is_some() {
            let article_id = item.id.clone();
            panel = panel.child(
                el().key("history-event-load")
                    .role("button")
                    .label("Load registered event detail")
                    .focusable(true)
                    .h(44.0)
                    .w_full()
                    .center()
                    .radius(12.0)
                    .fill(theme.accent)
                    .on_press(move |state: &mut State| {
                        state.begin_history_event_refresh(&article_id)
                    })
                    .child(text("Load event detail").color(theme.accent_text)),
            );
        } else {
            panel = panel.child(
                row()
                    .key("history-event-unavailable")
                    .w_full()
                    .padding(8.0)
                    .radius(8.0)
                    .fill(theme.bg)
                    .child(text("No registered event detail").color(theme.text_secondary)),
            );
        }
    }
    if let Some(url) = safe_external_url(&item.url) {
        panel = panel.child(
            el().key("detail-open")
                .role("button")
                .label("Open selected article")
                .focusable(true)
                .h(44.0)
                .w_full()
                .center()
                .radius(12.0)
                .fill(theme.accent)
                .href(url.to_owned())
                .child(text("↗ Open article").color(theme.accent_text)),
        );
    }
    panel
}

pub(super) fn history_event_panel(state: &State, theme: ThemeTokens) -> El {
    let mut panel = col()
        .key("history-event-detail")
        .w(286.0)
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
    let display = bounded_display_label(
        &format!("{label} · {count}"),
        SUMMARY_DISPLAY_CHARS,
    );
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
        .w(286.0)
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
        .w(286.0)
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
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            el().size(38.0, 38.0)
                .radius(11.0)
                .center()
                .fill(theme.accent)
                .child(text("S").font(type_::TITLE).color(theme.accent_text)),
        )
        .child(
            col()
                .gap(1.0)
                .child(text("Siftivra").font(type_::TITLE).color(theme.text))
                .child(text("Discover what matters").color(theme.text_secondary)),
        )
}

#[cfg(test)]
mod tests {
    use super::{
        bounded_display_label, detail_reading_action_state, refresh_control_semantics,
        workspace_nav_key, workspace_nav_label,
    };
    use siftivra_core::reading::ReadingStatus;
    use crate::state::Workspace;

    #[test]
    fn refresh_is_interactive_only_in_feed_workspace() {
        assert!(refresh_control_semantics(Workspace::Feed).accepts_activation());
        assert!(!refresh_control_semantics(Workspace::ReadingList).accepts_activation());
        assert!(!refresh_control_semantics(Workspace::Hidden).accepts_activation());
    }

    #[test]
    fn workspace_navigation_has_stable_keys_and_selected_labels() {
        let entries = [
            ("Feed", "workspace-feed"),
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
    fn display_labels_are_bounded_without_changing_accessible_source_names() {
        assert_eq!(bounded_display_label("short", 10), "short");
        assert_eq!(bounded_display_label("abcdefghijklmnop", 8), "abcdefgh…");
        assert_eq!(bounded_display_label("研究資料", 3), "研究資…");
    }

    #[test]
    fn detail_reading_actions_toggle_the_existing_mutually_exclusive_status() {
        assert_eq!(
            detail_reading_action_state("save", ReadingStatus::Unread),
            (ReadingStatus::Saved, "Save article", "☆", false)
        );
        assert_eq!(
            detail_reading_action_state("save", ReadingStatus::Saved),
            (ReadingStatus::Unread, "Unsave article", "★", true)
        );
        assert_eq!(
            detail_reading_action_state("read", ReadingStatus::Read),
            (ReadingStatus::Unread, "Mark unread", "✓", true)
        );
        assert_eq!(
            detail_reading_action_state("hide", ReadingStatus::Hidden),
            (ReadingStatus::Unread, "Unhide article", "×", true)
        );
    }
}
