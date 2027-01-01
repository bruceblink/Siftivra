use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::{El, col, row, text};
use siftivra_core::briefing::{Coverage, CoverageState};

use super::{
    timestamp,
    widgets::{eyebrow, muted},
};

fn status(state: CoverageState, local_feed: bool) -> &'static str {
    match state {
        CoverageState::Fresh if local_feed => "Local file parsed",
        CoverageState::Empty if local_feed => "Empty local feed",
        CoverageState::Fresh => "Fresh snapshot",
        CoverageState::Partial => "Partial coverage",
        CoverageState::Offline => "Offline · cached",
        CoverageState::Unavailable => "Unavailable",
        CoverageState::Empty => "No matching results",
        CoverageState::Permission => "Permission required",
    }
}

pub(super) fn view(coverage: &Coverage, state: &State, theme: ThemeTokens) -> El {
    let local_feed = state.briefing.is_local_feed();
    let title = status(coverage.state, local_feed);
    let summary = if local_feed {
        format!(
            "Imported {} · No remote refresh",
            timestamp(coverage.observed_ms)
        )
    } else {
        format!(
            "{}/{} sources · {} failed{}",
            coverage.sources_succeeded,
            coverage.sources_total,
            coverage.sources_failed,
            if coverage.sources_denied > 0 {
                format!(" · {} denied", coverage.sources_denied)
            } else {
                String::new()
            }
        )
    };
    let period = match (coverage.period_start_ms, coverage.period_end_ms) {
        (Some(start), Some(end)) => {
            format!(
                "Period start: {}\nPeriod end: {}",
                timestamp(start),
                timestamp(end)
            )
        }
        _ => "Period: Not recorded".to_owned(),
    };
    let last = coverage
        .last_success_ms
        .map(timestamp)
        .unwrap_or_else(|| "None recorded".to_owned());
    let open = state.briefing.coverage_open;
    let mut panel = col().key("briefing-coverage").w_full().gap(8.0).child(
        row()
            .key("briefing-coverage-toggle")
            .w_full()
            .min_h(44.0)
            .px(10.0)
            .py(6.0)
            .gap(8.0)
            .center_y()
            .role("button")
            .label(if open {
                "Hide coverage details"
            } else {
                "Show coverage details"
            })
            .focusable(true)
            .tab_always(true)
            .press_on_return()
            .a11y_selected(open)
            .focus_selected(open)
            .radius(theme.radius.control)
            .border(1.0, theme.card_border)
            .fill(theme.card)
            .hover_fill(theme.hover)
            .focus_ring(2.0, 2.0, theme.focus)
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(eyebrow(title, theme))
                    .child(muted(summary, theme)),
            )
            .child(
                text(if open { "Hide" } else { "Details" })
                    .font(typography::CAPTION)
                    .color(theme.text_secondary),
            )
            .on_press(|s: &mut State| s.briefing_toggle_coverage()),
    );
    if open {
        panel = panel.child(muted(&coverage.scope, theme));
        if !local_feed {
            panel = panel.child(muted(
                format!(
                    "{period}\nLast success: {last}\nRecorded: {}",
                    timestamp(coverage.observed_ms)
                ),
                theme,
            ));
        }
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::{CoverageState, status};

    #[test]
    fn local_file_status_does_not_imply_a_remote_refresh() {
        assert_eq!(status(CoverageState::Fresh, true), "Local file parsed");
        assert_eq!(status(CoverageState::Empty, true), "Empty local feed");
        assert_eq!(status(CoverageState::Fresh, false), "Fresh snapshot");
        assert_eq!(status(CoverageState::Empty, false), "No matching results");
    }
}
