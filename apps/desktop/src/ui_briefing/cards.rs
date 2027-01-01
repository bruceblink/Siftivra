use crate::briefing::BriefingMode;
use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::{El, Tx, col, row, text};
use siftivra_core::briefing::{EventCard, FollowState, SelectionReason, UpdateKind};

use super::{
    coverage, timestamp,
    widgets::{eyebrow, heading, muted},
};

pub(super) fn reason_label(reason: SelectionReason) -> &'static str {
    match reason {
        SelectionReason::ImportantChange => "Important change",
        SelectionReason::SlowTrend => "Long-term trend",
        SelectionReason::Correction => "Correction to revisit",
        SelectionReason::FeedReport => "Unreviewed headline",
    }
}

fn card_key(group: &str, item: &EventCard) -> String {
    crate::briefing::card_focus_key(group, item)
}

/// Find the list control to restore when a wide evidence pane becomes compact.
pub(super) fn selected_key(state: &State) -> Option<String> {
    let groups = if state.briefing.mode == BriefingMode::Following {
        vec![("following", state.briefing.following_page().cards)]
    } else {
        let overview = state.briefing.reviewed_page().overview;
        vec![
            ("correction", overview.corrections),
            ("change", overview.changes),
            ("trend", overview.trends),
            ("report", state.briefing.report_page().cards),
        ]
    };
    let find = |by_update| {
        groups.iter().find_map(|(group, cards)| {
            cards
                .iter()
                .find(|card| {
                    if by_update {
                        Some(card.update.key) == state.briefing.selected_update
                    } else {
                        Some(card.id) == state.briefing.selected_event
                    }
                })
                .map(|card| card_key(group, card))
        })
    };
    find(true).or_else(|| find(false))
}

fn card(item: EventCard, group_key: &str, state: &State, theme: ThemeTokens) -> El {
    let update = item.update.key;
    let selected = state.briefing.selected_update == Some(update);
    let status = match item.follow_state {
        Some(FollowState::Paused) => "Paused",
        Some(FollowState::Active) => "Following",
        None => reason_label(item.reason),
    };
    let unread = match (state.briefing.mode, item.follow_state) {
        (BriefingMode::Following, Some(FollowState::Active)) if item.unseen > 0 => {
            format!(" · {} unreviewed", item.unseen)
        }
        _ => String::new(),
    };
    let date_label = match item.update.kind {
        UpdateKind::Headline {
            published_ms: Some(ms),
        } => format!("Published {}", timestamp(ms)),
        UpdateKind::Headline { published_ms: None } => "Publication date unknown".to_owned(),
        _ => timestamp(item.update.visible_ms),
    };
    let card_key = card_key(group_key, &item);
    col()
        .key(card_key.clone())
        .role("button")
        .label(format!("{} · {status}{unread}", item.title))
        .focusable(true)
        .tab_always(true)
        .press_on_return()
        .a11y_selected(selected)
        .focus_selected(selected)
        .w_full()
        .min_w(0.0)
        .px(10.0)
        .py(12.0)
        .gap(5.0)
        .radius(theme.radius.surface)
        .border(
            1.0,
            if selected {
                theme.focus
            } else {
                theme.card_border
            },
        )
        .fill(if selected { theme.selected } else { theme.card })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .children(
            matches!(state.briefing.mode, BriefingMode::Following).then(|| eyebrow(status, theme)),
        )
        .child(heading(item.title, typography::ROW_TITLE, theme))
        .child(
            col()
                .w_full()
                .pl(theme.spacing.sm)
                .gap(2.0)
                .child(muted(format!("{} · {}", item.topic, item.region), theme))
                .child(
                    text(format!("{date_label}{unread}"))
                        .font(typography::META)
                        .color(theme.text_secondary)
                        .wrap_anywhere(),
                ),
        )
        .on_press(move |state: &mut State, tx: &mut Tx| {
            state.briefing_select_update(update);
            // Preserve the explicitly opened event when the split view narrows.
            state.briefing_enter_detail(card_key.clone());
            state.briefing.resize_detail_focus = None;
            tx.scroll_to_instant("briefing-detail-scroll", 0.0, 0.0);
            tx.focus("briefing-event-title", true);
        })
}

fn group(
    key: &str,
    label: &str,
    items: Vec<EventCard>,
    state: &State,
    theme: ThemeTokens,
    card_right_inset: f32,
) -> Option<El> {
    if items.is_empty() {
        return None;
    }
    Some(
        col()
            .key(format!("briefing-group-{key}"))
            .w_full()
            .pl(theme.spacing.lg)
            .pr(card_right_inset)
            .gap(8.0)
            .child(
                text(label)
                    .key("group-title")
                    .font(typography::ACTION)
                    .color(theme.text),
            )
            .children(items.into_iter().map(|item| card(item, key, state, theme))),
    )
}

fn reports(state: &State, theme: ThemeTokens, card_right_inset: f32) -> Option<El> {
    let page = state.briefing.report_page();
    if page.total == 0 {
        return None;
    }
    let end = page.offset + page.cards.len();
    let mut section = col()
        .key("briefing-report-section")
        .w_full()
        .gap(8.0)
        .child(group(
            "report",
            "Unreviewed feed headlines",
            page.cards,
            state,
            theme,
            card_right_inset,
        )?)
        .child(col().pl(theme.spacing.lg).child(muted(
            format!("{}–{} of {} headlines", page.offset + 1, end, page.total),
            theme,
        )));
    section = section.children(paging(
        page.offset / 20,
        page.total.div_ceil(20),
        true,
        theme,
    ));
    Some(section)
}

fn paging(page: usize, pages: usize, report: bool, theme: ThemeTokens) -> Option<El> {
    if pages <= 1 {
        return None;
    }
    let kind = if report { "report" } else { "reviewed" };
    let previous = super::widgets::button_surface(
        format!("briefing-{kind}-previous"),
        "Previous",
        false,
        theme,
    );
    let next =
        super::widgets::button_surface(format!("briefing-{kind}-next"), "Next", false, theme);
    Some(
        col()
            .key(format!("briefing-{kind}-paging"))
            .w_full()
            .pl(theme.spacing.lg)
            .gap(4.0)
            .child(muted(format!("Page {} of {pages}", page + 1), theme))
            .child(
                row()
                    .gap(8.0)
                    .child(if page > 0 {
                        previous.on_press(move |s: &mut State, tx: &mut Tx| {
                            if report {
                                s.briefing_report_previous();
                            } else {
                                s.briefing_reviewed_previous();
                            }
                            tx.scroll_to_instant("briefing-list-scroll", 0.0, 0.0);
                        })
                    } else {
                        previous.disabled(true).focusable(false)
                    })
                    .child(if page + 1 < pages {
                        next.on_press(move |s: &mut State, tx: &mut Tx| {
                            if report {
                                s.briefing_report_next();
                            } else {
                                s.briefing_reviewed_next();
                            }
                            tx.scroll_to_instant("briefing-list-scroll", 0.0, 0.0);
                        })
                    } else {
                        next.disabled(true).focusable(false)
                    }),
            ),
    )
}

pub(super) fn list(state: &State, theme: ThemeTokens, width: f32, card_right_inset: f32) -> El {
    let mut list = col()
        .key("briefing-card-list")
        .w_full()
        .min_w(0.0)
        .gap(16.0)
        .pb(16.0);
    match state.briefing.mode {
        BriefingMode::Overview => {
            let page = state.briefing.reviewed_page();
            let overview = page.overview;
            list = list.child(
                heading("Source overview", typography::PANEL_TITLE, theme)
                    .key("briefing-list-title"),
            );
            if let Some(coverage) = overview.coverage {
                list = list.child(
                    col()
                        .key("briefing-coverage-inset")
                        .pl(theme.spacing.sm)
                        .child(coverage::view(&coverage, state, theme)),
                );
            } else {
                list = list.child(
                    muted("Coverage has not been recorded for this period.", theme)
                        .key("briefing-coverage-empty"),
                );
            }
            let empty = overview.changes.is_empty()
                && overview.trends.is_empty()
                && overview.corrections.is_empty()
                && state.briefing.report_page().total == 0;
            list = list
                .children(group(
                    "correction",
                    "Corrections and new evidence",
                    overview.corrections,
                    state,
                    theme,
                    card_right_inset,
                ))
                .children(group(
                    "change",
                    "Important changes",
                    overview.changes,
                    state,
                    theme,
                    card_right_inset,
                ))
                .children(group(
                    "trend",
                    "Long-term trends",
                    overview.trends,
                    state,
                    theme,
                    card_right_inset,
                ))
                .children(paging(page.page, page.pages, false, theme))
                .children(reports(state, theme, card_right_inset));
            if empty {
                list = list.child(muted("No verified changes are available in this snapshot. Check coverage above for the reason.", theme).key("briefing-overview-empty"));
            }
        }
        BriefingMode::Following => {
            let enabled = state.briefing.personalization_enabled();
            list = list
                .child(
                    heading("Following", typography::PANEL_TITLE, theme).key("briefing-list-title"),
                )
                .child(
                    col()
                        .key("briefing-following-controls")
                        .pl(theme.spacing.sm)
                        .gap(8.0)
                        .child(muted(
                            "Your followed events stay separate from the public overview.",
                            theme,
                        ))
                        .child(super::widgets::button(
                            "briefing-personalization",
                            if enabled {
                                "Turn personalization off"
                            } else {
                                "Turn personalization on"
                            },
                            false,
                            theme,
                            move |s| s.briefing_set_personalization(!enabled),
                        )),
                )
                .child(
                    col()
                        .key("briefing-topic-rules-inset")
                        .pl(theme.spacing.sm)
                        .pr(card_right_inset)
                        .child(super::topic_rules::view(
                            state,
                            theme,
                            (width - theme.spacing.sm - card_right_inset).max(0.0),
                        )),
                );
            let page = state.briefing.following_page();
            let items = page.cards;
            if items.is_empty() {
                list = list.child(
                    muted(
                        if enabled {
                            "No followed events yet. Open an event in Overview to follow it."
                        } else {
                            "Personalization is off. Your follows and review history are retained."
                        },
                        theme,
                    )
                    .key("briefing-following-empty"),
                );
            } else {
                list = list
                    .children(group(
                        "following",
                        "Your events",
                        items,
                        state,
                        theme,
                        card_right_inset,
                    ))
                    .children(paging(page.page, page.pages, false, theme));
            }
        }
    }
    list
}
