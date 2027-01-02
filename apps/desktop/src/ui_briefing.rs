//! Local briefing views. All decisions and persisted state belong to the host.

use crate::briefing::{BriefingDay, BriefingMode};
use crate::design_system::{ThemeTokens, typography};
use crate::display_time::timestamp;
use crate::state::State;
use rune::{Cx, El, ScrollSpec, col, row};

#[path = "ui_briefing/cards.rs"]
mod cards;
#[path = "ui_briefing/chart.rs"]
mod chart;
#[path = "ui_briefing/coverage.rs"]
mod coverage;
#[path = "ui_briefing/detail.rs"]
mod detail;
#[path = "ui_briefing/evidence.rs"]
mod evidence;
#[path = "ui_briefing/feed_address.rs"]
mod feed_address;
#[path = "ui_briefing/filters.rs"]
mod filters;
#[path = "ui_briefing/history.rs"]
mod history;
#[path = "ui_briefing/picker.rs"]
mod picker;
#[path = "ui_briefing/topic_rules.rs"]
mod topic_rules;
#[path = "ui_briefing/widgets.rs"]
mod widgets;

use widgets::{button, button_surface, eyebrow, heading, muted, rule};

fn header(state: &State, theme: ThemeTokens, compact: bool) -> El {
    let appearance = state.appearance.toggle_label();
    col()
        .key("briefing-header")
        .w_full()
        .gap(12.0)
        .child(
            row()
                .key("briefing-header-title-row")
                .w_full()
                .center_y()
                .gap(12.0)
                .child(
                    col()
                        .key("briefing-brand-title")
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(eyebrow("SIFTIVRA  /  LOCAL EDITION · Local time", theme))
                        .child(
                            row()
                                .key("briefing-title-actions")
                                .center_y()
                                .gap(theme.spacing.md)
                                .child(
                                    heading("Daily briefing", typography::PAGE_TITLE, theme)
                                        .key("briefing-page-title"),
                                )
                                .child(history::controls(state, theme)),
                        )
                        .child(
                            col()
                                .key("briefing-source-status")
                                .min_w(0.0)
                                .pl(theme.spacing.sm)
                                .child(muted(
                                    if state.briefing.needs_source() {
                                        format!(
                                            "{} · {}",
                                            state.briefing.source_label,
                                            state.briefing.persistence_label
                                        )
                                    } else {
                                        format!(
                                            "{} · {} · Snapshot {}",
                                            state.briefing.source_label,
                                            state.briefing.persistence_label,
                                            timestamp(state.briefing.as_of_ms())
                                        )
                                    },
                                    theme,
                                )),
                        ),
                )
                .child(button("briefing-theme", appearance, false, theme, |s| {
                    s.toggle_appearance();
                }))
                .child(
                    button_surface("briefing-close", "Back to reader", false, theme).on_press(
                        |s: &mut State, tx: &mut rune::Tx| {
                            s.close_briefing();
                            tx.focus("workspace-briefing", true);
                        },
                    ),
                ),
        )
        .children(
            (!compact
                || !state.briefing.compact_detail && state.briefing.selected_evidence().is_none())
            .then(|| {
                col()
                    .key("briefing-nav-inset")
                    .w_full()
                    .pl(theme.spacing.sm)
                    .child(navigation(state, theme))
            }),
        )
        .children(
            (!compact)
                .then(|| filters::view(state, theme))
                .flatten()
                .map(|panel| {
                    col()
                        .key("briefing-filters-inset")
                        .pl(theme.spacing.sm)
                        .child(panel)
                }),
        )
        .children(
            (!compact)
                .then(|| picker::controls(state, theme))
                .flatten()
                .map(|panel| {
                    col()
                        .key("briefing-files-inset")
                        .pl(theme.spacing.sm)
                        .child(panel)
                }),
        )
}

pub(super) fn history_on_key(state: &mut State, event: &rune::KeyEvent, tx: &rune::Tx) -> bool {
    history::on_key(state, event, tx)
}

fn navigation(state: &State, theme: ThemeTokens) -> El {
    let mode = state.briefing.mode;
    let mut nav = row()
        .key("briefing-nav")
        .w_full()
        .center_y()
        .gap(typography::CONTROL_GAP)
        .child(button(
            "briefing-overview",
            "Overview",
            mode == BriefingMode::Overview,
            theme,
            |s| {
                s.briefing_show_overview();
            },
        ))
        .child(button(
            "briefing-following",
            "Following",
            mode == BriefingMode::Following,
            theme,
            |s| {
                s.briefing_show_following();
            },
        ))
        .child(button(
            "briefing-local-files",
            "Progress",
            state.briefing.controls_open,
            theme,
            |s| {
                if s.briefing.filters_open {
                    s.briefing_toggle_filters();
                }
                s.briefing_toggle_controls();
            },
        ))
        .child(button(
            "briefing-filters",
            "Filters",
            state.briefing.filters_open,
            theme,
            |s| {
                if s.briefing.controls_open {
                    s.briefing_toggle_controls();
                }
                s.briefing_toggle_filters();
            },
        ));
    if state.briefing.is_example {
        nav = nav
            .child(col().w(12.0))
            .child(button(
                "briefing-yesterday",
                "Previous day",
                state.briefing.day == BriefingDay::Yesterday,
                theme,
                |s| {
                    s.briefing_set_day(BriefingDay::Yesterday);
                },
            ))
            .child(button(
                "briefing-today",
                "Today",
                state.briefing.day == BriefingDay::Today,
                theme,
                |s| {
                    s.briefing_set_day(BriefingDay::Today);
                },
            ));
    }
    nav
}

fn notice(key: &'static str, label: &str, theme: ThemeTokens) -> El {
    col()
        .key(key)
        .w_full()
        .padding(10.0)
        .radius(theme.radius.control)
        .border(1.0, theme.card_border)
        .fill(theme.surface)
        .role("status")
        .label(label)
        .child(muted(label, theme))
}

// The native window has a 960px minimum. Use the usable body width so that
// compact navigation remains reachable at that size.
const SPLIT_WIDTH: f32 = 1000.0;
const WORKSPACE_GAP: f32 = 24.0;

fn list_scroll(
    state: &State,
    theme: ThemeTokens,
    compact: bool,
    width: f32,
    card_right_inset: f32,
) -> El {
    let mut scroll = col()
        .key("briefing-list-scroll")
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_scroll_offset_state::<State>(|s, pos, _| {
            s.briefing_record_list_scroll(f64::from(pos.offset[1]))
        })
        .child(cards::list(state, theme, width, card_right_inset));
    let focus = compact
        .then(|| state.briefing.return_focus.clone())
        .flatten();
    let offset = state.briefing.list_scroll;
    if focus.is_some() || offset > 0.0 {
        scroll = scroll.on_mount(move |_: &mut State, tx| {
            tx.scroll_to_instant_f64("briefing-list-scroll", 0.0, offset);
            if let Some(key) = &focus {
                tx.focus(key.clone(), true);
            }
        });
    }
    if compact {
        scroll.w_full().grow(1.0)
    } else {
        scroll.w(width).h_full()
    }
}

fn detail_scroll(state: &State, theme: ThemeTokens, width: f32) -> El {
    let detail = if let Some(source) = state.briefing.selected_evidence() {
        evidence::view(source, state, theme)
    } else {
        col()
            .key("briefing-event-scroll-content")
            .w_full()
            .on_mount(|s: &mut State, tx| {
                if let Some((opener, offset, resized)) = s.briefing.take_evidence_return() {
                    let fallback = if s.briefing.selected_detail().is_some() {
                        "briefing-event-title"
                    } else {
                        "briefing-overview"
                    };
                    if let Some(opener) = opener {
                        tx.read_layout::<State>(opener.clone(), move |_, rect, tx| {
                            if rect.is_some() && resized {
                                tx.scroll_center_unless_visible_in_instant(
                                    "briefing-detail-scroll",
                                    opener.clone(),
                                );
                            } else {
                                tx.scroll_to_instant_f64(
                                    "briefing-detail-scroll",
                                    0.0,
                                    if rect.is_some() { offset } else { 0.0 },
                                );
                            }
                            tx.focus(if rect.is_some() { &opener } else { fallback }, true);
                        });
                    } else {
                        tx.scroll_to_instant("briefing-detail-scroll", 0.0, 0.0);
                        tx.focus(fallback, true);
                    }
                }
            })
            .child(detail::view(state, theme, width))
    };
    col()
        .key("briefing-detail-scroll")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .on_layout::<State>(|s, [_, _, width, height]| {
            s.briefing.record_detail_viewport(width, height);
        })
        .on_scroll_offset_state::<State>(|s, pos, _| {
            s.briefing.record_event_scroll(f64::from(pos.offset[1]));
        })
        .child(detail)
}

fn compact_content(state: &State, theme: ThemeTokens, width: f32) -> El {
    if state.briefing.filters_open || state.briefing.controls_open {
        let panel = filters::view(state, theme).or_else(|| picker::controls(state, theme));
        return col()
            .key("briefing-panel-scroll")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .children(panel);
    }
    let evidence = state.briefing.selected_evidence().is_some();
    if !state.briefing.compact_detail && !evidence {
        return list_scroll(state, theme, true, width, theme.spacing.lg);
    }
    let mut page = detail_scroll(state, theme, width).w_full();
    if evidence && !state.briefing.compact_detail {
        let focus = cards::selected_key(state).unwrap_or_else(|| "briefing-overview".into());
        page = page.on_mount(move |s: &mut State, _| s.briefing_enter_detail(focus.clone()));
    }
    page
}

// A breakpoint change reparents the scroll regions. Restore the remembered
// detail control once the new tree is visible.
fn workspace_lifecycle(workspace: El, state: &State, compact: bool) -> El {
    // Capture before Rune reparents controls and chooses a temporary focus.
    let remembered_focus = state.briefing.resize_detail_focus.clone();
    workspace.on_mount(move |s: &mut State, tx| {
        let changed = s.briefing.compact_layout != compact;
        s.briefing.compact_layout = compact;
        if !changed {
            return;
        }
        s.briefing.resize_detail_focus = remembered_focus.clone();
        let evidence = s.briefing.selected_evidence().is_some();
        if compact && s.briefing.resize_detail_focus.is_some() {
            s.briefing.compact_detail = true;
            if s.briefing.return_focus.is_none() {
                s.briefing.return_focus = cards::selected_key(s);
            }
        }
        if !compact || s.briefing.compact_detail || evidence {
            let offset = if evidence {
                s.briefing.evidence_scroll
            } else {
                s.briefing.event_scroll
            };
            tx.scroll_to_instant_f64("briefing-detail-scroll", 0.0, offset);
            if let Some(key) = remembered_focus.clone() {
                tx.read_layout::<State>(key.clone(), move |_, rect, tx| {
                    if rect.is_some() {
                        tx.focus(key, true);
                    }
                });
            }
        }
    })
}

/// Wide windows retain separate scroll regions. Compact windows navigate
/// between list, event and evidence while preserving the list position.
fn content(state: &State, theme: ThemeTokens, width: f32, page_inset: f32, compact: bool) -> El {
    if state.briefing.needs_source()
        && !(compact && (state.briefing.controls_open || state.briefing.filters_open))
    {
        return feed_address::editor(state, theme);
    }
    if compact {
        let workspace = col()
            .key("briefing-compact-workspace")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(compact_content(state, theme, width));
        return workspace_lifecycle(workspace, state, true);
    }
    let list_width = (width * 0.32).clamp(280.0, 460.0);
    let detail_width = width - list_width - 2.0 * WORKSPACE_GAP - 1.0;
    // The right gutter ends at the divider's left edge. The page inset and
    // group inset together determine the matching distance from the window.
    let card_right_inset = page_inset + theme.spacing.lg - WORKSPACE_GAP;
    let workspace = row()
        .key("briefing-workspace")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(WORKSPACE_GAP)
        .child(list_scroll(
            state,
            theme,
            false,
            list_width,
            card_right_inset,
        ))
        .child(
            col()
                .key("briefing-workspace-divider")
                .w(1.0)
                .h_full()
                .fill(theme.separator)
                .a11y_hidden(),
        )
        .child(detail_scroll(state, theme, detail_width));
    workspace_lifecycle(workspace, state, false)
}

pub(super) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = ThemeTokens::for_mode(state.appearance);
    let width = cx.window_width();
    let inset = if width >= 1300.0 { 36.0 } else { 20.0 };
    let body_width = width - inset * 2.0;
    let compact = body_width < SPLIT_WIDTH;
    col()
        .key("briefing-page")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(theme.bg)
        .child(
            col()
                .key("briefing-chrome")
                .w_full()
                .h(36.0)
                .window_drag()
                .fill(theme.chrome),
        )
        .child(
            col()
                .key("briefing-body")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .px(inset)
                .py(16.0)
                .gap(typography::CONTENT_GAP)
                .children(crate::ui::ui_layout::pending_quit_notice(state, theme))
                .child(header(state, theme, compact))
                .children(
                    state
                        .briefing
                        .import_notice
                        .as_deref()
                        .map(|s| notice("briefing-import-notice", s, theme)),
                )
                .children(
                    state
                        .briefing
                        .profile_notice
                        .as_deref()
                        .map(|s| notice("briefing-profile-notice", s, theme)),
                )
                .children(
                    state
                        .briefing
                        .error
                        .as_deref()
                        .map(|s| notice("briefing-error-notice", s, theme)),
                )
                .child(rule(theme))
                .child(content(state, theme, body_width, inset, compact)),
        )
}

/// Reporting-period anchors are calendar labels and retain their UTC date.
pub(super) fn period_date(ms: u64) -> String {
    crate::feed::format_unix_millis(ms)
        .and_then(|s| s.get(..10).map(str::to_owned))
        .unwrap_or_else(|| "Date unavailable".to_owned())
}

#[cfg(test)]
#[path = "ui_briefing/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "ui_briefing/evidence_return_tests.rs"]
mod evidence_return_tests;

#[cfg(test)]
#[path = "ui_briefing/history_tests.rs"]
mod history_tests;

#[cfg(test)]
#[path = "ui_briefing/native_layout_tests.rs"]
mod native_layout_tests;

#[cfg(test)]
#[path = "ui_briefing/topic_rules_tests.rs"]
mod topic_rules_tests;

#[cfg(test)]
#[test]
fn unsubscribed_start_has_no_fictional_news() {
    for width in [960., 1440.] {
        let render = |state| {
            let mut rt = rune::Runtime::new(
                state,
                crate::ui::view,
                (width, 640.),
                rune::Env::new(true, 1.),
            );
            rt.frame(0.);
            rt
        };
        let has = |rt: &rune::Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .any(|e| !e.exiting && e.key.as_deref() == Some(key))
        };
        let rt = render(State::without_sources());
        assert!(!rt.state.briefing.is_example);
        assert!(rt.state.briefing.selected_update.is_none());
        assert!(has(&rt, "briefing-no-subscriptions"));
        assert!(has(&rt, "briefing-feed-address"));
        assert!(has(&rt, "briefing-feed-empty"));
        assert!(has(&rt, "briefing-catalog-empty"));

        for (address, expected) in [
            ("http://example.org/feed", "briefing-feed-invalid"),
            ("https://127.0.0.1/feed", "briefing-feed-invalid"),
            ("https://example.org/atom.xml", "briefing-feed-valid"),
        ] {
            let mut draft = State::without_sources();
            draft.briefing.feed_address = rune::TextEdit::new(address);
            let edited = render(draft);
            assert!(has(&edited, expected));
            assert!(has(&edited, "briefing-catalog-empty"));
            assert!(!has(&edited, "briefing-feed-check"));
            assert!(has(&edited, "briefing-feed-clear"));
            assert!(edited.state.briefing.needs_source());
        }
        let mut progress = State::without_sources();
        progress.briefing.controls_open = true;
        assert!(has(&render(progress), "briefing-open-progress"));

        let mut sample = State::without_sources();
        State::briefing_scene(&mut sample);
        let demo = render(sample);
        assert!(demo.state.briefing.is_example);
        assert!(!has(&demo, "briefing-no-subscriptions"));
    }
}
