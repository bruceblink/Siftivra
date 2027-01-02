#[path = "metric_change.rs"]
mod metric_change;
use crate::design_system::{ThemeTokens, typography};
use rune::{El, col, row};
use siftivra_core::briefing::{MetricValue, PointView, SeriesView};

use super::{
    evidence, period_date, timestamp,
    widgets::{eyebrow, heading, muted, rule},
};

pub(super) fn metric(value: &MetricValue) -> String {
    match value.denominator {
        Some(total) => format!("{} of {} {}", value.numerator, total, value.unit),
        None => format!("{} {}", value.numerator, value.unit),
    }
}

fn fraction(point: &PointView, maximum: u64, ratios: bool) -> Option<f32> {
    let value = point.value.as_ref()?;
    let scale = if ratios { value.denominator? } else { maximum };
    (scale > 0).then(|| (value.numerator as f64 / scale as f64).clamp(0.0, 1.0) as f32)
}

fn point_view(
    point: &PointView,
    maximum: u64,
    ratios: bool,
    key: String,
    theme: ThemeTokens,
) -> El {
    let value = point
        .value
        .as_ref()
        .map(metric)
        .unwrap_or_else(|| "Missing or withdrawn".to_owned());
    let mut item = col()
        .w_full()
        .gap(4.0)
        .child(muted(
            format!(
                "Period {} · {value} · revision {}",
                period_date(point.at_ms),
                point.revision
            ),
            theme,
        ))
        .child(muted(
            format!("Available {}", timestamp(point.visible_ms)),
            theme,
        ));
    if let Some(fraction) = fraction(point, maximum, ratios) {
        let track = row()
            .w_full()
            .h(8.0)
            .radius(4.0)
            .fill(theme.selected)
            .a11y_hidden();
        item = item.child(if fraction > 0.0 {
            let filled = col()
                .w(0.0)
                .grow(fraction)
                .h(8.0)
                .radius(4.0)
                .fill(theme.accent);
            let empty = col().w(0.0).grow(1.0 - fraction).h(8.0);
            if fraction < 1.0 {
                track.child(filled).child(empty)
            } else {
                track.child(filled)
            }
        } else {
            track
        });
    }
    item.child(evidence::item(&point.evidence, key, false, theme))
}

pub(super) fn view(series: &SeriesView, theme: ThemeTokens) -> El {
    let period = match (series.points.first(), series.points.last()) {
        (Some(first), Some(last)) => {
            format!("{} – {}", period_date(first.at_ms), period_date(last.at_ms))
        }
        _ => "No observations in this period".to_owned(),
    };
    let ratios = series
        .points
        .iter()
        .chain(&series.history)
        .filter_map(|p| p.value.as_ref())
        .any(|v| v.denominator.is_some());
    let maximum = series
        .points
        .iter()
        .chain(&series.history)
        .filter_map(|p| p.value.as_ref().map(|v| v.numerator))
        .max()
        .unwrap_or(0);
    let scale = if ratios {
        "Bar scale · share of the stated denominator".to_owned()
    } else {
        format!("Bar scale · 0 to {maximum} {}", series.unit)
    };
    let panel = col()
        .key(format!("briefing-series-{}", series.id))
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .child(eyebrow("Data comparison", theme))
        .child(heading(&series.label, typography::PANEL_TITLE, theme));
    let mut content = col()
        .w_full()
        .pl(theme.spacing.sm)
        .gap(8.0)
        .child(muted(
            format!("{} · {} · {period}", series.region, series.unit),
            theme,
        ))
        .child(muted(&series.definition, theme))
        .child(metric_change::summary(series, theme))
        .child(muted(scale, theme));
    for (index, point) in series.points.iter().enumerate() {
        content = content.child(point_view(
            point,
            maximum,
            ratios,
            format!("series-{}-point-{index}", series.id),
            theme,
        ));
    }
    if !series.history.is_empty() {
        content = content.child(eyebrow("Earlier revisions", theme));
        for (index, point) in series.history.iter().enumerate() {
            content = content.child(point_view(
                point,
                maximum,
                ratios,
                format!("series-{}-history-{index}", series.id),
                theme,
            ));
        }
    }
    panel.child(rule(theme)).child(content)
}
