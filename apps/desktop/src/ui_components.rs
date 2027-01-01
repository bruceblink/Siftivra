use rune::{El, col, icon, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::{ThemeTokens, typography};
use crate::feed::SourceOption;
use crate::state::{State, Workspace};
use crate::ui_kit::{
    CONTENT_INSET, ControlSemantics, SECONDARY_INSET, button, icons, inspector_card,
};

use super::super::source_summary;
use super::status_message;
use super::ui_feed_new_items::feed_new_items_button;
use super::ui_geometry::WORKSPACE_HEADER_HEIGHT;

const SOURCE_BUTTON_DISPLAY_CHARS: usize = 20;
const SUMMARY_SOURCE_DISPLAY_CHARS: usize = 12;
const STATUS_STYLE: rune::tok::TextStyle = typography::META;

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
    nav_item(
        format!("source-{}", source.id),
        source_button_label(&source.name, selected),
        bounded_display_label(&source.name, SOURCE_BUTTON_DISPLAY_CHARS),
        &icons::NEWSPAPER,
        selected,
        theme,
    )
    .on_press(move |state: &mut State| {
        state.close_utility_panel();
        state.select_source(&source_id);
    })
}

/// All sidebar rows reserve the same icon column and text origin.
pub(super) fn nav_item(
    key: impl Into<String>,
    accessible: String,
    label: String,
    glyph: &'static rune::Icon,
    selected: bool,
    theme: ThemeTokens,
) -> El {
    let key = key.into();
    row()
        .key(key.clone())
        .role("button")
        .label(accessible)
        .focusable(true)
        .focus_selected(selected)
        .a11y_selected(selected)
        .w_full()
        .h(typography::CONTROL_HEIGHT)
        .px(SECONDARY_INSET)
        .gap(typography::CONTROL_GAP)
        .center_y()
        .radius(theme.radius.control)
        .fill(if selected { theme.selected } else { theme.card })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(
            icon(glyph, 16.0)
                .color(if selected {
                    theme.focus
                } else {
                    theme.text_secondary
                })
                .a11y_hidden(),
        )
        .child(
            text(label)
                .key(format!("{key}-label"))
                .font(typography::ACTION)
                .color(theme.text)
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
    nav_item(
        workspace_nav_key(label),
        workspace_nav_label(label, active),
        display_label.to_owned(),
        icon_asset,
        active,
        theme,
    )
}

fn workspace_nav_key(label: &str) -> &'static str {
    match label {
        "Feed" => "workspace-feed",
        "Discover" => "workspace-discover",
        "History archive" => "workspace-history",
        "Reading list" => "workspace-reading-list",
        "Read later" => "workspace-later",
        "Hidden" => "workspace-hidden",
        "Daily briefing" => "workspace-briefing",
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
        Workspace::Later => ("Read later", "Articles you marked to read later."),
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
            state.begin_history_refresh(query);
        });
    }
    let enabled = matches!(state.workspace, Workspace::Feed | Workspace::Discover);
    let semantics = refresh_control_semantics(state.workspace);
    let label = if state.workspace == Workspace::Discover && state.discover_mock_return.is_some() {
        "Refresh local mock source"
    } else if state.workspace == Workspace::Discover {
        "Reload crawler fixture"
    } else if enabled && state.crawler_fixture.is_some() {
        "Refresh synthetic crawler source"
    } else if enabled && state.remote_feed_endpoint.is_some() {
        "Refresh connected remote feed"
    } else if enabled && state.has_empty_remote_directory() {
        "Refresh discovered remote feed"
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
            if state.workspace == Workspace::Discover && state.discover_mock_return.is_some() {
                state.refresh_crawler_fixture(false);
            } else if state.workspace == Workspace::Discover {
                state.discover_fixture();
            } else if !state.refresh_crawler_fixture(false) && !state.refresh_connected_feed() {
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
    let (title, mut description) = workspace_copy(state.workspace);
    if state.workspace == Workspace::Discover && state.discover_mock_return.is_some() {
        description = "Local mock sources · Select a source and refresh the preview.";
    }
    let _ = stack_rows;
    let heading = row()
        .key("workspace-heading")
        .w_full()
        .h(WORKSPACE_HEADER_HEIGHT)
        .px(CONTENT_INSET)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(
            text(title)
                .key("workspace-title")
                .font(typography::PAGE_TITLE)
                .color(theme.text)
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
        .children(feed_new_items_button(state, theme))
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
                .key("workspace-status")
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
                .px(CONTENT_INSET + SECONDARY_INSET)
                .pt(typography::CONTROL_GAP)
                .pb(SECONDARY_INSET)
                .gap(typography::CONTROL_GAP)
                .child(
                    text(description)
                        .key("workspace-description")
                        .font(typography::BODY)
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
        _ => match state.crawler_discovery_note() {
            Some(notice) if state.status == crate::feed::FeedStatus::Refreshed => notice,
            _ => status_message(state),
        },
    };
    let mut chars = label.chars();
    let bounded = chars.by_ref().take(MAX_STATUS_CHARS).collect::<String>();
    if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        label
    }
}

// Summaries share the dark inspector's padding and shape in both appearances.
fn summary_card(key: &'static str, theme: ThemeTokens) -> El {
    let card = inspector_card(key, theme)
        .px(theme.spacing.lg)
        .radius(theme.radius.surface);
    if theme.dark {
        card
    } else {
        card.border_sides([1.0, 1.0, 1.0, 1.0], theme.separator)
    }
}

pub(super) fn summary_panel(items: &[FeedItem], theme: ThemeTokens) -> El {
    let summaries = source_summary(items)
        .into_iter()
        .take(6)
        .collect::<Vec<_>>();
    let mut panel = summary_card("source-summary", theme)
        .grow(1.0)
        .min_h(68.0)
        .child(
            row().w_full().center_y().justify_between().children([
                text("Sources")
                    .font(typography::ROW_TITLE)
                    .color(theme.text),
                text(format!("{} visible", items.len()))
                    .font(STATUS_STYLE)
                    .color(theme.text_secondary),
            ]),
        );
    if summaries.is_empty() {
        return panel.child(
            col().w_full().px(SECONDARY_INSET).child(
                text("No sources yet")
                    .font(STATUS_STYLE)
                    .color(theme.text_secondary),
            ),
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
        panel = panel.child(
            row()
                .w_full()
                .px(SECONDARY_INSET)
                .gap(typography::CONTROL_GAP)
                .children(sources),
        );
    }
    panel
}

pub(super) fn reading_summary(items: &[FeedItem], state: &State, theme: ThemeTokens) -> El {
    let mut counts = [("Saved", 0_usize), ("Read", 0_usize), ("Hidden", 0_usize)];
    for item in items {
        for (index, action) in [
            ReadingStatus::Saved,
            ReadingStatus::Read,
            ReadingStatus::Hidden,
        ]
        .into_iter()
        .enumerate()
        {
            if state.article_action_active(item, action) {
                counts[index].1 += 1;
            }
        }
    }
    let metrics = counts.into_iter().map(|(label, count)| {
        text(format!("{label} {count}"))
            .font(STATUS_STYLE)
            .color(theme.text_secondary)
            .wrap_anywhere()
    });
    summary_card("reading-summary", theme)
        .grow(1.0)
        .min_h(68.0)
        .child(
            text("Reading")
                .font(typography::ROW_TITLE)
                .color(theme.text),
        )
        .child(
            row()
                .w_full()
                .px(SECONDARY_INSET)
                .gap(typography::CONTROL_GAP)
                .children(metrics),
        )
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
        assert!(!refresh_control_semantics(Workspace::Later).accepts_activation());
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
            ("Read later", "workspace-later"),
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
