//! Event versions in occurrence order. The host owns selection and review state.

use crate::briefing::{BriefingState, TimelineOrder};
use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::{Align, El, Tx, col, el, row};
use siftivra_core::briefing::{EstimateView, EvidenceRole, UpdateKey, UpdateKind, UpdateView};

use super::super::{
    timestamp,
    widgets::{body, button, button_surface, eyebrow, heading, muted},
};
use super::kind_label;

const TIME_WIDTH: f32 = 148.0;
const AXIS_WIDTH: f32 = 16.0;
const DOT_TOP: f32 = 6.0;

fn id(key: UpdateKey) -> String {
    format!("{}-{}-{}", key.event, key.node, key.version)
}

fn order_control(order: TimelineOrder, theme: ThemeTokens) -> El {
    row()
        .key("briefing-timeline-order")
        .role("group")
        .label("Timeline order")
        .center_y()
        .gap(theme.spacing.xs)
        .child(button(
            "briefing-timeline-oldest",
            "Oldest first",
            order == TimelineOrder::OldestFirst,
            theme,
            |state| state.briefing.timeline_order = TimelineOrder::OldestFirst,
        ))
        .child(button(
            "briefing-timeline-newest",
            "Newest first",
            order == TimelineOrder::NewestFirst,
            theme,
            |state| state.briefing.timeline_order = TimelineOrder::NewestFirst,
        ))
}

/// Each row owns a full-height segment so the rail follows wrapped content and
/// joins the next row without a fixed event height. The final segment ends at its dot.
fn axis(key: &str, last: bool, theme: ThemeTokens) -> El {
    let rail = el()
        .key(format!("timeline-rail-{key}"))
        .absolute(7.0, 0.0)
        .w(2.0)
        .fill(theme.separator)
        .a11y_hidden();
    let rail = if last {
        rail.h(DOT_TOP + 5.0)
    } else {
        rail.h_full()
    };
    col()
        .w(AXIS_WIDTH)
        .mr(theme.spacing.md)
        .self_stretch()
        .a11y_hidden()
        .child(rail)
        .child(
            el().key(format!("timeline-dot-{key}"))
                .absolute(3.0, DOT_TOP)
                .size(10.0, 10.0)
                .radius(5.0)
                .fill(theme.accent)
                .a11y_hidden(),
        )
}

fn actions(update: &UpdateView, theme: ThemeTokens) -> El {
    let key = update.key;
    let id = id(key);
    let mut actions = row()
        .key(format!("timeline-actions-{id}"))
        .flex_wrap()
        .gap(theme.spacing.sm)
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
    if !update.seen {
        actions = actions.child(button(
            format!("timeline-review-{id}"),
            "Mark this update reviewed",
            false,
            theme,
            move |state| state.briefing_acknowledge(key),
        ));
    }
    actions
}

fn content(update: &UpdateView, selected: bool, checkpoint: bool, theme: ThemeTokens) -> El {
    let key = update.key;
    let id = id(key);
    let mut panel = col()
        .key(format!("timeline-content-{id}"))
        .grow(1.0)
        .min_w(0.0)
        .pb(theme.spacing.xl)
        .gap(theme.spacing.sm)
        .child(
            heading(kind_label(update.kind), typography::ROW_TITLE, theme)
                .key(format!("timeline-kind-{id}"))
                .role("heading"),
        )
        .child(body(&update.text, theme).key(format!("timeline-text-{id}")))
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
            .key(format!("timeline-meta-{id}")),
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
        panel = panel.child(muted("Selected update", theme).key(format!("timeline-selected-{id}")));
    } else {
        panel = panel.child(actions(update, theme));
    }
    panel
}

fn item(
    update: &UpdateView,
    selected: bool,
    checkpoint: bool,
    last: bool,
    theme: ThemeTokens,
) -> El {
    let id = id(update.key);
    let time = timestamp(update.occurred_ms);
    row()
        .key(format!("timeline-{id}"))
        .role("listitem")
        .w_full()
        .min_w(0.0)
        .items_stretch()
        .child(
            col().w(TIME_WIDTH).mr(theme.spacing.md).pt(2.0).child(
                muted(&time, theme)
                    .key(format!("timeline-time-{id}"))
                    .label(format!("Occurred {time}"))
                    .w_full()
                    .align(Align::End),
            ),
        )
        .child(axis(&id, last, theme))
        .child(content(update, selected, checkpoint, theme))
}

pub(in crate::ui::ui_briefing) fn view(
    updates: &[UpdateView],
    selected: Option<UpdateKey>,
    briefing: &BriefingState,
    theme: ThemeTokens,
) -> El {
    let order = briefing.timeline_order;
    // Review checkpoints use the underlying chronological order in both views.
    let checkpoint = updates
        .iter()
        .rfind(|update| update.seen)
        .map(|update| update.key);
    // Always use chronological indices, even when the display order is reversed.
    let routine = |i: usize| {
        if updates.len() <= 6 || i == 0 || i + 3 >= updates.len() {
            return false;
        }
        let u = &updates[i];
        Some(u.key) != selected
            && Some(u.key) != checkpoint
            && !matches!(u.kind, UpdateKind::Correction | UpdateKind::Withdrawal)
            && u.estimate != EstimateView::Disputed
            && !u
                .evidence
                .iter()
                .any(|e| matches!(e.role, EvidenceRole::Contradicts | EvidenceRole::Withdrawn))
    };
    let count = (0..updates.len()).filter(|&i| routine(i)).count();
    let mut toggle_pending = count > 0;
    let mut timeline = col().key("briefing-timeline-items").role("list").w_full();
    for index in 0..updates.len() {
        let source_index = match order {
            TimelineOrder::OldestFirst => index,
            TimelineOrder::NewestFirst => updates.len() - 1 - index,
        };
        let update = &updates[source_index];
        if routine(source_index) {
            let event = update.key.event;
            let expanded = briefing.expanded_timeline == Some(event);
            if toggle_pending {
                toggle_pending = false;
                let label = if expanded {
                    "Collapse earlier updates".to_string()
                } else if count == 1 {
                    "Show 1 earlier update".to_string()
                } else {
                    format!("Show {count} earlier updates")
                };
                timeline = timeline.child(
                    row()
                        .w_full()
                        .min_w(0.0)
                        .items_stretch()
                        .role("listitem")
                        .child(el().w(TIME_WIDTH).mr(theme.spacing.md))
                        .child(axis("fold", false, theme))
                        .child(col().pb(theme.spacing.md).child(button(
                            "briefing-timeline-fold",
                            label,
                            expanded,
                            theme,
                            move |s| s.briefing.expanded_timeline = (!expanded).then_some(event),
                        ))),
                );
            }
            if !expanded {
                continue;
            }
        }
        timeline = timeline.child(item(
            update,
            selected == Some(update.key),
            checkpoint == Some(update.key),
            index + 1 == updates.len(),
            theme,
        ));
    }
    col()
        .key("briefing-timeline")
        .w_full()
        .min_w(0.0)
        .gap(theme.spacing.md)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(theme.spacing.sm)
                .justify_between()
                .child(
                    heading("Timeline", typography::PANEL_TITLE, theme)
                        .key("briefing-timeline-title"),
                )
                .child(order_control(order, theme)),
        )
        .child(muted(
            "Review each version when you are ready. Opening an event does not mark it reviewed.",
            theme,
        ))
        .child(timeline)
}
