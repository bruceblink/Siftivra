use crate::design_system::{ThemeTokens, typography};
use crate::state::State;
use rune::{El, ScrollSpec, col, row};
use siftivra_core::briefing::BriefingFilter;

use super::widgets::{button, eyebrow, muted, surface};

const DAY_MS: u64 = 86_400_000;

fn choices(state: &State, values: Vec<String>, region: bool, theme: ThemeTokens) -> El {
    let filter = &state.briefing.filter;
    let current = if region {
        &filter.region
    } else {
        &filter.topic
    };
    let mut choices = col()
        .w_full()
        .h(112.0)
        .gap(4.0)
        .scroll(ScrollSpec::default());
    for (index, value) in std::iter::once(None)
        .chain(values.into_iter().map(Some))
        .enumerate()
    {
        let mut next = filter.clone();
        if region {
            next.region = value.clone();
        } else {
            next.topic = value.clone();
        }
        let label = value
            .clone()
            .unwrap_or_else(|| if region { "All regions" } else { "All topics" }.to_owned());
        choices = choices.child(
            button(
                format!(
                    "briefing-filter-{}-{index}",
                    if region { "region" } else { "topic" }
                ),
                label,
                *current == value,
                theme,
                move |s| s.briefing_set_filter(next.clone()),
            )
            .w_full(),
        );
    }
    col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(eyebrow(if region { "Region" } else { "Topic" }, theme))
        .child(choices)
}

pub(super) fn view(state: &State, theme: ThemeTokens) -> Option<El> {
    if !state.briefing.filters_open {
        return None;
    }
    let options = state.briefing.filter_options();
    let now = state.briefing.as_of_ms();
    let mut time = row().w_full().gap(typography::CONTROL_GAP);
    for (label, days) in [
        ("All time", None),
        ("7 days", Some(7)),
        ("30 days", Some(30)),
    ] {
        let since = days.map(|d| now.saturating_sub(d * DAY_MS));
        let mut next: BriefingFilter = state.briefing.filter.clone();
        next.since_ms = since;
        time = time.child(button(
            format!("briefing-filter-time-{label}"),
            label,
            state.briefing.filter.since_ms == since,
            theme,
            move |s| s.briefing_set_filter(next.clone()),
        ));
    }
    Some(surface("briefing-filter-panel", theme)
        .child(eyebrow("Time of occurrence", theme))
        .child(time)
        .child(row().w_full().gap(12.0)
            .child(choices(state, options.regions, true, theme))
            .child(choices(state, options.topics, false, theme)))
        .child(muted("Filters apply to reviewed events. Feed headlines are available when filters are cleared.", theme))
        .child(button("briefing-filter-reset", "Clear filters", false, theme,
            |s| s.briefing_set_filter(BriefingFilter::default()))))
}
