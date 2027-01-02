//! Compare adjacent reported periods, never two revisions of one observation.
use super::{MetricValue, SeriesView, ThemeTokens, heading, muted, period_date, typography};
use rune::{El, Icon, col, icon, row};
use std::cmp::Ordering;

static UP: Icon = Icon::svg(
    "siftivra-increase",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"><path d="M4 20L20 4M9 4H20V15"/></svg>"#,
);
static DOWN: Icon = Icon::svg(
    "siftivra-decrease",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"><path d="M4 4L20 20M9 20H20V9"/></svg>"#,
);
static FLAT: Icon = Icon::svg(
    "siftivra-unchanged",
    r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" fill="none"><path d="M3 12H21M16 7L21 12L16 17"/></svg>"#,
);

fn change(a: &MetricValue, b: &MetricValue) -> Option<(Ordering, String)> {
    if a.unit != b.unit {
        return None;
    }
    let (order, amount) = match (a.denominator, b.denominator) {
        (None, None) => (
            b.numerator.cmp(&a.numerator),
            format!("{} · {}", b.numerator.abs_diff(a.numerator), a.unit),
        ),
        (Some(x), Some(y)) if x > 0 && y > 0 && a.numerator <= x && b.numerator <= y => {
            // Subtract exact cross products first: even a tiny change must not read as zero.
            let old = u128::from(a.numerator) * u128::from(y);
            let new = u128::from(b.numerator) * u128::from(x);
            let points = new.abs_diff(old) as f64 / (x as f64 * y as f64) * 100.;
            let amount = if points < 0.1 {
                "<0.1".to_owned()
            } else {
                format!("{points:.1}")
            };
            (new.cmp(&old), format!("{amount} percentage points"))
        }
        _ => return None,
    };
    Some((
        order,
        match order {
            Ordering::Greater => format!("Up {amount}"),
            Ordering::Less => format!("Down {amount}"),
            Ordering::Equal => "Unchanged".into(),
        },
    ))
}

pub(super) fn summary(series: &SeriesView, theme: ThemeTokens) -> El {
    let mut panel = col().w_full().min_w(0.).gap(theme.spacing.xs);
    if let [.., a, b] = series.points.as_slice() {
        let delta = a
            .value
            .as_ref()
            .zip(b.value.as_ref())
            .and_then(|(a, b)| change(a, b));
        let mut line = row().w_full().min_w(0.).center_y().gap(theme.spacing.sm);
        let label = if let Some((order, text)) = delta {
            let glyph = match order {
                Ordering::Greater => &UP,
                Ordering::Less => &DOWN,
                Ordering::Equal => &FLAT,
            };
            line = line.child(icon(glyph, 20.).color(theme.accent).a11y_hidden());
            text
        } else {
            "No comparable change".to_owned()
        };
        panel = panel
            .child(
                line.child(
                    heading(label, typography::ROW_TITLE, theme)
                        .key(format!("series-change-{}", series.id))
                        .min_w(0.)
                        .grow(1.),
                ),
            )
            .child(muted(
                format!("{} → {}", period_date(a.at_ms), period_date(b.at_ms)),
                theme,
            ));
    }
    let gaps = series.points.iter().filter(|p| p.value.is_none()).count();
    if gaps > 0 {
        let noun = if gaps == 1 { "period" } else { "periods" };
        panel = panel.child(
            muted(
                format!("{gaps} missing or withdrawn {noun} · not treated as zero"),
                theme,
            )
            .key(format!("series-gaps-{}", series.id)),
        );
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::*;
    fn value(numerator: u64, denominator: Option<u64>) -> MetricValue {
        MetricValue {
            numerator,
            denominator,
            unit: "people".into(),
        }
    }
    #[test]
    fn shares_compare_rates_not_counts() {
        let a = value(80, Some(100));
        assert_eq!(
            change(&a, &value(170, Some(200))).unwrap().1,
            "Up 5.0 percentage points"
        );
        assert_eq!(
            change(&a, &value(90, Some(120))).unwrap().1,
            "Down 5.0 percentage points"
        );
        assert_eq!(change(&a, &value(4, Some(5))).unwrap().1, "Unchanged");
        assert!(change(&a, &value(0, None)).is_none());
        assert!(change(&a, &value(0, Some(0))).is_none());
    }
    #[test]
    fn small_differences_keep_their_direction() {
        let max = u64::MAX;
        assert_eq!(
            change(&value(max, Some(max)), &value(max - 1, Some(max)))
                .unwrap()
                .1,
            "Down <0.1 percentage points"
        );
        assert_eq!(
            change(&value(max, None), &value(max - 1, None)).unwrap().1,
            "Down 1 · people"
        );
    }
}
