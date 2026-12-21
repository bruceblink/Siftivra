use rune::tok::{self, type_};
use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{SourceOption, load_remote_history_snapshot, safe_external_url};
use crate::state::{PersistenceState, State, Workspace};

use super::super::source_summary;

pub(super) fn source_button(source: &SourceOption, state: &State, theme: tok::Theme) -> El {
    let selected = state.selected_source == source.id;
    let source_id = source.id.clone();
    row()
        .key(format!("source-{}", source.id))
        .role("button")
        .label(format!("Select source {}", source.name))
        .focusable(true)
        .focus_selected(selected)
        .h(34.0)
        .w_full()
        .px(10.0)
        .center_y()
        .radius(9.0)
        .fill(if selected { tok::accent(0, true) } else { theme.bg })
        .on_press(move |state: &mut State| state.selected_source = source_id.clone())
        .child(text(source.name.clone()).color(theme.text))
}

pub(super) fn workspace_nav_button(icon: &str, label: &str, active: bool, theme: tok::Theme) -> El {
    row()
        .role("button")
        .label(format!("Open {label} workspace"))
        .focusable(true)
        .h(38.0)
        .w_full()
        .px(10.0)
        .center_y()
        .radius(10.0)
        .fill(if active { tok::accent(0, true) } else { theme.card })
        .child(text(format!("{icon}  {label}")).color(theme.text))
}

pub(super) fn persistence_control_copy(state: &State) -> Option<(&'static str, bool)> {
    if state.persistence_provider.is_none() {
        return None;
    }
    match state.persistence_state {
        PersistenceState::SessionOnly => None,
        PersistenceState::Unlocking => Some(("Unlocking local storage…", false)),
        PersistenceState::Unlocked => Some(("Lock local storage", true)),
        PersistenceState::Locked | PersistenceState::Unavailable => {
            Some(("Unlock local storage", true))
        }
    }
}

pub(super) fn activate_persistence_control(state: &mut State) {
    match state.persistence_state {
        PersistenceState::Unlocked => state.lock_persistence(),
        PersistenceState::Locked | PersistenceState::Unavailable => {
            let _ = state.unlock_persistence();
        }
        PersistenceState::SessionOnly | PersistenceState::Unlocking => {}
    }
}

pub(super) fn persistence_control(state: &State, theme: tok::Theme) -> Option<El> {
    let (label, actionable) = persistence_control_copy(state)?;
    let mut button = el()
        .key("persistence-lock")
        .role("button")
        .label(label)
        .focusable(actionable)
        .h(34.0)
        .w_full()
        .px(10.0)
        .center()
        .radius(9.0)
        .fill(if actionable { tok::accent(0, true) } else { theme.bg })
        .child(text(label).color(theme.text));
    if actionable {
        button = button.on_press(activate_persistence_control);
    }
    Some(
        col()
            .key("persistence-control")
            .w_full()
            .padding(9.0)
            .gap(5.0)
            .radius(9.0)
            .fill(theme.bg)
            .child(text("Local storage").color(theme.text_secondary))
            .child(button),
    )
}

pub(super) fn pill(label: impl Into<String>, active: bool, theme: tok::Theme) -> El {
    row()
        .h(28.0)
        .px(10.0)
        .center_y()
        .radius(14.0)
        .fill(if active { tok::accent(0, true) } else { theme.bg })
        .child(text(label.into()).color(theme.text))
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

pub(super) fn refresh_action(state: &State, theme: tok::Theme) -> El {
    if state.workspace == Workspace::History {
        return el()
            .key("history-search")
            .role("button")
            .label("Search remote history (explicit opt-in)")
            .focusable(true)
            .size(150.0, 38.0)
            .radius(9.0)
            .center()
            .fill(tok::accent(0, true))
            .on_press(|state: &mut State| {
                let query = state.history_query.text.clone();
                state.begin_history_refresh_with_snapshot(query, load_remote_history_snapshot);
            })
            .child(text("Search history").color(theme.text));
    }
    el()
        .key("refresh")
        .role("button")
        .label("Refresh local fixture")
        .focusable(true)
        .size(150.0, 38.0)
        .radius(9.0)
        .center()
        .fill(tok::accent(0, true))
        .on_press(|state: &mut State| state.refresh_fixture())
        .child(text("↻ Refresh").color(theme.text))
}

pub(super) fn hero_panel(state: &State, visible_count: usize, theme: tok::Theme) -> El {
    let (title, eyebrow, description) = workspace_copy(state.workspace);
    col()
        .key("workspace-hero")
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(12.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    col()
                        .grow(1.0)
                        .gap(4.0)
                        .child(text(eyebrow).color(tok::accent(0, true)))
                        .child(text(title).font(type_::TITLE).color(theme.text))
                        .child(text(description).color(theme.text_secondary)),
                )
                .child(refresh_action(state, theme)),
        )
        .child(
            row()
                .gap(7.0)
                .child(pill("● Read-only mode", true, theme))
                .child(pill(format!("{visible_count} visible"), false, theme))
                .child(pill(state.status.label(), false, theme)),
        )
}

pub(super) fn detail_panel(selected_item: Option<&FeedItem>, state: &State, theme: tok::Theme) -> El {
    let mut panel = col()
        .key("article-detail")
        .w(250.0)
        .shrink()
        .min_w(200.0)
        .padding(14.0)
        .gap(8.0)
        .radius(12.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row()
                .w_full()
                .children([
                    text("Article detail").font(type_::BODY).color(theme.text),
                    text(" ").color(theme.text_secondary),
                ]),
        );
    let Some(item) = selected_item else {
        return panel.child(
            text("Use Up or Down to select an article.").color(theme.text_secondary),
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
        .child(text(format!("Source · {source_names}")).color(tok::accent(0, true)))
        .child(text(item.title.clone()).font(type_::BODY).color(theme.text))
        .child(text("Selected · ready to open").color(theme.text_secondary))
        .child(text(format!("Published · {}", item.published_at)).color(theme.text_secondary))
        .child(text(format!("Article ID · {}", item.id)).color(theme.text_secondary))
        .child(text(format!("Status · {status_label}")).color(theme.text_secondary));
    if let Some(url) = safe_external_url(&item.url) {
        panel = panel.child(
            el()
                .key("detail-open")
                .role("button")
                .label("Open selected article")
                .focusable(true)
                .h(38.0)
                .w_full()
                .center()
                .radius(9.0)
                .fill(tok::accent(0, true))
                .href(url.to_owned())
                .child(text("↗ Open article").color(theme.text)),
        );
    }
    panel
}

fn summary_row(label: String, count: usize, theme: tok::Theme) -> El {
    row()
        .w_full()
        .h(30.0)
        .px(8.0)
        .center_y()
        .radius(8.0)
        .fill(theme.bg)
        .child(text(format!("{label} · {count}")).color(theme.text))
}

pub(super) fn summary_panel(items: &[FeedItem], theme: tok::Theme) -> El {
    let summaries = source_summary(items);
    let mut panel = col()
        .key("source-summary")
        .w(250.0)
        .shrink()
        .min_w(200.0)
        .padding(14.0)
        .gap(7.0)
        .radius(12.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(
            row()
                .w_full()
                .children([
                    text("Source distribution").font(type_::BODY).color(theme.text),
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

pub(super) fn reading_summary(items: &[FeedItem], state: &State, theme: tok::Theme) -> El {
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
        .w(250.0)
        .shrink()
        .min_w(200.0)
        .padding(14.0)
        .gap(7.0)
        .radius(12.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(text("Reading state").font(type_::BODY).color(theme.text))
        .children(
            counts
                .into_iter()
                .map(|(label, count)| summary_row(label.to_owned(), count, theme)),
        )
}

pub(super) fn brand(theme: tok::Theme) -> El {
    row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            el()
                .size(38.0, 38.0)
                .radius(11.0)
                .center()
                .fill(tok::accent(0, true))
                .child(text("S").font(type_::TITLE).color(theme.text)),
        )
        .child(
            col()
                .gap(1.0)
                .child(text("Siftivra").font(type_::TITLE).color(theme.text))
                .child(text("Discover what matters").color(theme.text_secondary)),
        )
}
