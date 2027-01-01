use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::{El, Tx, col, row};
use siftivra_core::briefing::{EstimateView, FollowState, UpdateKind, UpdateView};
use std::collections::BTreeSet;

use super::{
    chart, evidence, timestamp,
    widgets::{body, button, button_surface, eyebrow, heading, muted, rule},
};

fn kind_label(kind: UpdateKind) -> &'static str {
    match kind {
        UpdateKind::Announced => "Announcement",
        UpdateKind::Planned => "Planned",
        UpdateKind::Effective => "Effective",
        UpdateKind::Correction => "Correction",
        UpdateKind::Withdrawal => "Withdrawal",
        UpdateKind::Context => "Context",
        UpdateKind::Headline { .. } => "Unreviewed feed headline",
    }
}

fn follow_actions(state: &State, id: u64, theme: ThemeTokens) -> El {
    let mut actions = row()
        .key("briefing-follow-actions")
        .gap(typography::CONTROL_GAP);
    match state.briefing.follow_state(id) {
        Some(FollowState::Active) => {
            actions = actions
                .child(button(
                    "briefing-pause",
                    "Pause updates",
                    false,
                    theme,
                    move |s| s.briefing_pause(id),
                ))
                .child(button(
                    "briefing-unfollow",
                    "Unfollow",
                    false,
                    theme,
                    move |s| s.briefing_unfollow(id),
                ));
        }
        Some(FollowState::Paused) => {
            actions = actions
                .child(button(
                    "briefing-resume",
                    "Resume following",
                    false,
                    theme,
                    move |s| s.briefing_follow(id),
                ))
                .child(button(
                    "briefing-unfollow",
                    "Unfollow",
                    false,
                    theme,
                    move |s| s.briefing_unfollow(id),
                ));
        }
        None if state.briefing.personalization_enabled() => {
            actions = actions.child(button(
                "briefing-follow",
                "Follow event",
                false,
                theme,
                move |s| s.briefing_follow(id),
            ));
        }
        None => {
            actions = actions.child(
                muted(
                    "Turn on personalization in Following to follow this event.",
                    theme,
                )
                .key("briefing-follow-disabled"),
            );
        }
    }
    actions
}

fn current_update(update: &UpdateView, theme: ThemeTokens) -> El {
    let key = update.key;
    let mut panel = col()
        .key("briefing-current-update")
        .w_full()
        .min_w(0.0)
        .pl(theme.spacing.sm)
        .gap(8.0)
        .child(eyebrow(kind_label(update.kind), theme).key("update-kind"))
        .child(body(&update.text, theme).key("update-text"))
        .child(rule(theme).key("update-rule"))
        .child(eyebrow("What remains uncertain", theme).key("update-limit-title"))
        .child(
            muted(
                if update.limitation.is_empty() {
                    "No limitation was recorded for this update."
                } else {
                    &update.limitation
                },
                theme,
            )
            .key("update-limit"),
        );
    if !matches!(update.kind, UpdateKind::Headline { .. }) {
        panel = panel.child(if update.seen {
            muted("This version is marked reviewed.", theme).key("update-reviewed")
        } else {
            button(
                "briefing-current-review",
                "Mark this update reviewed",
                false,
                theme,
                move |state| state.briefing_acknowledge(key),
            )
        });
    }
    if update.estimate == EstimateView::Disputed {
        panel = panel.child(
            muted(
                "Sources report different values. Review their evidence below.",
                theme,
            )
            .key("update-disputed"),
        );
    }
    panel = panel.child(eyebrow("Sources and evidence", theme).key("update-evidence-title"));
    if update.evidence.is_empty() {
        panel.child(
            muted("No source excerpt is available for this update.", theme)
                .key("update-evidence-empty"),
        )
    } else {
        panel.children(update.evidence.iter().enumerate().map(|(index, item)| {
            evidence::item(
                item,
                format!("current-evidence-{index}"),
                matches!(update.kind, UpdateKind::Headline { .. }),
                theme,
            )
        }))
    }
}

fn timeline_item(update: &UpdateView, selected: bool, checkpoint: bool, theme: ThemeTokens) -> El {
    let key = update.key;
    let id = format!("{}-{}-{}", key.event, key.node, key.version);
    let mut panel = col()
        .key(format!("timeline-{id}"))
        .w_full()
        .min_w(0.0)
        .pl(theme.spacing.sm)
        .gap(8.0)
        .child(rule(theme).key("timeline-rule"))
        .child(
            eyebrow(
                format!(
                    "{} · {}",
                    kind_label(update.kind),
                    timestamp(update.occurred_ms)
                ),
                theme,
            )
            .key("timeline-kind"),
        )
        .child(
            muted(
                format!(
                    "Available {} · Version {} · {}",
                    timestamp(update.visible_ms),
                    key.version,
                    if update.seen {
                        "Reviewed"
                    } else {
                        "Not marked reviewed"
                    }
                ),
                theme,
            )
            .key("timeline-meta"),
        );
    if checkpoint {
        panel = panel.child(
            eyebrow(
                format!(
                    "Latest reviewed update in timeline · Version {}",
                    key.version
                ),
                theme,
            )
            .key(format!("timeline-checkpoint-{id}")),
        );
    }
    if selected {
        panel = panel.child(muted("Selected update", theme).key("timeline-selected"));
    } else {
        panel = panel
            .child(body(&update.text, theme).key("timeline-text"))
            .child(
                button_surface(
                    format!("timeline-select-{id}"),
                    "View this update",
                    false,
                    theme,
                )
                .on_press(move |state: &mut State, tx: &mut Tx| {
                    state.briefing_select_update(key);
                    tx.focus("briefing-event-title", true);
                }),
            );
    }
    if !selected && !update.seen {
        panel = panel.child(button(
            format!("timeline-review-{id}"),
            "Mark this update reviewed",
            false,
            theme,
            move |state| state.briefing_acknowledge(key),
        ));
    }
    panel
}

fn headline_view(title: &str, update: &UpdateView, state: &State, theme: ThemeTokens) -> El {
    let UpdateKind::Headline { published_ms } = update.kind else {
        unreachable!()
    };
    let published = published_ms
        .map(timestamp)
        .unwrap_or_else(|| "Unknown".to_owned());
    let mut page = col()
        .key("briefing-headline-page")
        .w_full()
        .gap(12.0)
        .child(
            col()
                .key("briefing-event-title")
                .focusable(true)
                .child(heading(title, typography::PAGE_TITLE, theme)),
        )
        .child(
            col()
                .key("headline-summary")
                .w_full()
                .pl(theme.spacing.sm)
                .gap(8.0)
                .child(muted(
                    format!(
                        "Published {published}\nImported {}",
                        timestamp(update.visible_ms)
                    ),
                    theme,
                ))
                .child(muted(&update.limitation, theme)),
        );
    let mut urls = BTreeSet::new();
    for item in &update.evidence {
        let url = item
            .excerpt
            .lines()
            .find_map(|line| line.strip_prefix("Original URL: "))
            .unwrap_or_else(|| item.citation.url.as_str());
        if urls.insert(url) {
            page = page.child(
                col()
                    .key(format!("headline-source-{}", urls.len()))
                    .w_full()
                    .pl(theme.spacing.sm)
                    .gap(8.0)
                    .child(eyebrow(&item.source, theme))
                    .child(muted(url, theme))
                    .child(evidence::source_action(
                        url,
                        state.briefing.is_example,
                        theme,
                        if urls.len() == 1 {
                            "briefing-open-source".into()
                        } else {
                            format!("briefing-open-source-{}", urls.len())
                        },
                    )),
            );
        }
    }
    if let Some(notice) = &state.briefing.link_notice {
        page = page.child(muted(notice, theme).key("headline-notice").role("status"));
    }
    page
}

pub(super) fn view(state: &State, theme: ThemeTokens, width: f32) -> El {
    let Some(detail) = state.briefing.selected_detail() else {
        return col()
            .w_full()
            .gap(8.0)
            .child(heading("Choose an event", typography::PAGE_TITLE, theme))
            .child(muted(
                "Select a change, trend, or correction to review its evidence.",
                theme,
            ));
    };
    let selected = state.briefing.selected_update;
    let update = detail
        .timeline
        .iter()
        .find(|u| Some(u.key) == selected)
        .unwrap_or(&detail.card.update);
    if matches!(update.kind, UpdateKind::Headline { .. }) {
        return headline_view(&detail.card.title, update, state, theme);
    }
    let title = col()
        .key("briefing-event-title")
        .grow(1.0)
        .min_w(0.0)
        .focusable(true)
        .child(heading(&detail.card.title, typography::PAGE_TITLE, theme));
    let actions = follow_actions(state, detail.card.id, theme);
    let title_row = if width >= 780.0 {
        col().key("briefing-title-row").w_full().gap(8.0).child(
            row()
                .w_full()
                .center_y()
                .gap(12.0)
                .child(title)
                .child(actions),
        )
    } else {
        col()
            .key("briefing-title-row")
            .w_full()
            .gap(8.0)
            .child(title)
            .child(col().pl(theme.spacing.sm).child(actions))
    };
    let mut page = col()
        .key("briefing-event-page")
        .w_full()
        .min_w(0.0)
        .gap(typography::CONTENT_GAP)
        .pb(24.0)
        .child(
            eyebrow(
                format!("{} · {}", detail.card.topic, detail.card.region),
                theme,
            )
            .key("briefing-event-meta"),
        )
        .child(title_row)
        .child(current_update(update, theme));
    if let Some(value) = &detail.card.comparison {
        page = page.child(
            col()
                .key("briefing-comparison")
                .pl(theme.spacing.sm)
                .child(muted(
                    format!("Latest comparable value · {}", chart::metric(value)),
                    theme,
                )),
        );
    }
    for series in &detail.series {
        page = page.child(chart::view(series, theme));
    }
    page = page
        .child(heading("Timeline", typography::PANEL_TITLE, theme).key("briefing-timeline-title"))
        .child(col().key("briefing-timeline-intro").pl(theme.spacing.sm).child(muted(
            "Review each version when you are ready. Opening an event does not mark it reviewed.",
            theme,
        )));
    // The timeline is already sorted by occurrence, visibility, node and version.
    // Acknowledging one exact version says nothing about any earlier entry.
    let checkpoint = detail
        .timeline
        .iter()
        .rfind(|entry| entry.seen)
        .map(|entry| entry.key);
    for entry in detail.timeline.iter().rev() {
        page = page.child(timeline_item(
            entry,
            Some(entry.key) == selected,
            Some(entry.key) == checkpoint,
            theme,
        ));
    }
    page
}
