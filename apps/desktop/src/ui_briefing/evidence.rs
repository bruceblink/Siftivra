use crate::design_system::{ThemeTokens, typography};
use crate::feed::safe_external_url;
use crate::state::State;
use rune::{El, Tx, col, row, text};
use siftivra_core::briefing::{
    EvidenceItem, EvidenceRole, SourceContentKind, SourceText, UpdateKind,
};
use siftivra_core::evidence::Measure;

use super::{
    timestamp,
    widgets::{body, button_surface, eyebrow, heading, muted, rule},
};

pub(super) fn role_label(role: EvidenceRole) -> &'static str {
    match role {
        EvidenceRole::Supports => "Supports",
        EvidenceRole::Contradicts => "Contradicts",
        EvidenceRole::Context => "Context",
        EvidenceRole::Copy => "Copy of another source",
        EvidenceRole::Withdrawn => "Withdrawn",
        EvidenceRole::Historical => "Earlier version",
        EvidenceRole::Unknown => "Independence unknown",
    }
}

fn content_label(kind: SourceContentKind) -> &'static str {
    match kind {
        SourceContentKind::AuthorizedExcerpt => "Authorized excerpt",
        SourceContentKind::Summary => "Recorded summary",
        SourceContentKind::Restricted => "Restricted source",
    }
}

/// Render only the content supplied in the snapshot. The original link is a
/// separate, explicit user action and is never fetched to fill a missing excerpt.
pub(super) fn content(kind: SourceContentKind, excerpt: &str, theme: ThemeTokens) -> El {
    let panel = col()
        .w_full()
        .gap(8.0)
        .child(eyebrow(content_label(kind), theme));
    if kind == SourceContentKind::Restricted {
        panel.child(muted(
            "The original text is restricted. No local text is available. Review the original source if you have access.",
            theme,
        ))
    } else {
        panel.child(body(excerpt, theme))
    }
}

pub(super) fn item(item: &EvidenceItem, key: String, headline: bool, theme: ThemeTokens) -> El {
    let citation = item.citation.clone();
    let value = match (item.value, item.measure) {
        (Some(n), Some(Measure::WaterCoverageBps)) => format!(" · {}.{:02}%", n / 100, n % 100),
        (Some(n), Some(Measure::PlannedCuts | Measure::ExecutedCuts)) => format!(" · {n} people"),
        _ => String::new(),
    };
    let (label, meta) = if headline {
        let original = item
            .excerpt
            .lines()
            .find_map(|line| line.strip_prefix("Original URL: "))
            .unwrap_or_else(|| item.citation.url.as_str());
        (item.source.clone(), original.to_owned())
    } else {
        (
            format!("{} · {}{value}", role_label(item.role), item.source),
            format!(
                "Version {} · Passage {} · {}",
                item.citation.version,
                item.citation.passage,
                content_label(item.content_kind)
            ),
        )
    };
    let focus_key = key.clone();
    let item = row()
        .key(key.clone())
        .w_full()
        .min_w(0.0)
        .min_h(44.0)
        .px(10.0)
        .py(6.0)
        .gap(8.0)
        .center_y()
        .role("button")
        .label(format!("{label} · {meta}"))
        .focusable(true)
        .tab_always(true)
        .press_on_return()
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
                .child(
                    text(label)
                        .font(typography::ACTION)
                        .color(theme.text)
                        .wrap_anywhere(),
                )
                .child(muted(meta, theme)),
        )
        .child(text("View").font(typography::CAPTION).color(theme.accent))
        .on_press(move |state: &mut State, tx: &mut Tx| {
            state.briefing_show_evidence_from(citation.clone(), key.clone());
            tx.scroll_to_instant("briefing-detail-scroll", 0.0, 0.0);
            tx.focus("briefing-evidence-title", true);
        });
    super::widgets::detail_focus(item, focus_key)
}

fn example_url(url: &str) -> bool {
    url.split_once("://")
        .and_then(|(_, rest)| rest.split(['/', '?', '#']).next())
        .and_then(|authority| authority.split(':').next())
        .is_some_and(|host| {
            host.eq_ignore_ascii_case("example") || host.to_ascii_lowercase().ends_with(".example")
        })
}

pub(super) fn source_action(url: &str, example: bool, theme: ThemeTokens, key: String) -> El {
    if example || example_url(url) {
        return muted("This example source link is for illustration only.", theme);
    }
    if safe_external_url(url).is_none() {
        return muted(
            "The original link is unavailable or cannot be opened safely.",
            theme,
        );
    }
    let url = url.to_owned();
    button_surface(key, "Open original source", false, theme).on_press(
        move |state: &mut State, tx: &mut Tx| {
            if let Some(safe) = safe_external_url(&url) {
                let result = tx.open_url_redacted_then(safe, |state: &mut State, result, _| {
                    state.briefing.link_notice = Some(if result.is_ok() {
                        "The system accepted the source link.".to_owned()
                    } else {
                        "The source could not be opened. You can copy the link above.".to_owned()
                    });
                });
                if result.is_err() {
                    state.briefing.link_notice =
                        Some("The source link could not be opened.".to_owned());
                }
            }
        },
    )
}

/// Only local feed imports construct this three-line summary. Preserve all
/// other excerpts verbatim, including their timestamps.
fn display_excerpt(excerpt: &str, local_feed: bool) -> String {
    if !local_feed
        || !excerpt.starts_with("Feed title only: ")
        || !excerpt.contains("\nOriginal URL: ")
    {
        return excerpt.to_owned();
    }
    let Some((body, raw)) = excerpt.rsplit_once("\nPublisher date: ") else {
        return excerpt.to_owned();
    };
    if raw.as_bytes().get(10) != Some(&b'T') || !raw.ends_with('Z') || raw.contains('\n') {
        return excerpt.to_owned();
    }
    let local = crate::display_time::published(raw);
    if local == "unknown" || local == "Time unavailable" {
        return excerpt.to_owned();
    }
    format!("{body}\nPublisher date: {local}")
}

pub(super) fn view(source: &SourceText, state: &State, theme: ThemeTokens, show_back: bool) -> El {
    let url = source.citation.url.as_str().to_owned();
    let headline = state
        .briefing
        .selected_detail()
        .is_some_and(|d| matches!(d.card.update.kind, UpdateKind::Headline { .. }));
    let excerpt = display_excerpt(
        &source.excerpt,
        state.briefing.is_local_feed() && source.source == "Local RSS/Atom file",
    );
    let panel = col()
        .w_full()
        .min_w(0.0)
        .gap(16.0)
        .pb(24.0)
        .children(show_back.then(|| {
            button_surface("briefing-evidence-back", "Back to event", false, theme).on_press(
                |state: &mut State, _tx: &mut Tx| {
                    state.briefing_close_evidence();
                },
            )
        }))
        .child(eyebrow("Evidence record", theme))
        .child(super::widgets::detail_focus(
            col()
                .key("briefing-evidence-title")
                .focusable(true)
                .child(heading(&source.source, typography::PAGE_TITLE, theme)),
            "briefing-evidence-title",
        ));
    let mut content = col()
        .w_full()
        .pl(theme.spacing.sm)
        .gap(16.0)
        .child(muted(
            if headline {
                format!("Imported {}", timestamp(source.visible_ms))
            } else {
                format!(
                    "Version {} · Passage {} · Available {}",
                    source.citation.version,
                    source.citation.passage,
                    timestamp(source.visible_ms)
                )
            },
            theme,
        ))
        .child(col().w_full().gap(8.0).child(rule(theme)).child(content(
            source.content_kind,
            &excerpt,
            theme,
        )))
        .child(muted(&url, theme));
    content = content.child(source_action(
        &url,
        state.briefing.is_example,
        theme,
        "briefing-open-source".into(),
    ));
    if let Some(notice) = &state.briefing.link_notice {
        content = content.child(muted(notice, theme).role("status"));
    }
    panel.child(content)
}

#[cfg(test)]
mod tests {
    use super::{SourceContentKind, content_label, display_excerpt};
    use crate::state::State;
    use rune::{Env, Runtime};

    #[test]
    fn content_labels_are_distinct() {
        assert_eq!(
            content_label(SourceContentKind::AuthorizedExcerpt),
            "Authorized excerpt"
        );
        assert_eq!(
            content_label(SourceContentKind::Summary),
            "Recorded summary"
        );
        assert_eq!(
            content_label(SourceContentKind::Restricted),
            "Restricted source"
        );
    }

    #[test]
    fn restricted_evidence_keeps_provenance_without_opening_a_link() {
        for (host, can_open) in [("briefing.example", false), ("briefing.test", true)] {
            check_restricted_evidence(host, can_open);
        }
    }

    fn check_restricted_evidence(host: &str, can_open: bool) {
        let mut input: serde_json::Value = serde_json::from_str(
            &include_str!("../briefing/example.json").replace("briefing.example", host),
        )
        .unwrap();
        input["sources"][1]["content_kind"] = "restricted".into();
        input["sources"][1]["excerpt"] = "".into();
        let path =
            std::env::temp_dir().join(format!("siftivra-source-{}.json", uuid::Uuid::new_v4()));
        std::fs::write(&path, serde_json::to_vec(&input).unwrap()).unwrap();
        let loaded = crate::briefing::load_file(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let mut state = State {
            briefing: crate::briefing::BriefingState::new(loaded),
            ..State::default()
        };
        state.open_briefing();
        state.briefing_select_event(1);
        let citation = state
            .briefing
            .selected_detail()
            .unwrap()
            .card
            .update
            .evidence
            .iter()
            .find(|item| item.citation.version == 2)
            .unwrap()
            .citation
            .clone();
        state.briefing_show_evidence(citation);
        let mut runtime =
            Runtime::new(state, crate::ui::view, (1280.0, 800.0), Env::new(true, 1.0));
        for _ in 0..8 {
            runtime.frame(1.0 / 60.0);
        }
        let elements = runtime.elements();
        let has_text = |needle: &str| {
            elements
                .iter()
                .any(|e| e.text.as_deref().is_some_and(|s| s.contains(needle)))
        };
        assert!(has_text("Restricted source"));
        assert!(has_text("Version 2 · Passage 1"));
        assert!(has_text("The original text is restricted"));
        assert!(has_text(&format!("https://{host}/northline/notice")));
        assert_eq!(
            elements
                .iter()
                .any(|e| e.key.as_deref() == Some("briefing-open-source")),
            can_open
        );
    }

    #[test]
    fn only_generated_local_feed_dates_are_localized() {
        let generated = "Feed title only: Example\nOriginal URL: https://example.test/a\nPublisher date: 2023-11-14T22:13:20Z";
        let expected = format!(
            "Feed title only: Example\nOriginal URL: https://example.test/a\nPublisher date: {}",
            crate::display_time::published("2023-11-14T22:13:20Z")
        );
        assert_eq!(display_excerpt(generated, true), expected);
        assert_eq!(display_excerpt(generated, false), generated);
        let ordinary = "A quoted report\nPublisher date: 2023-11-14T22:13:20Z";
        assert_eq!(display_excerpt(ordinary, true), ordinary);
        let unknown = "Feed title only: Example\nOriginal URL: https://example.test/a\nPublisher date: Unknown";
        assert_eq!(display_excerpt(unknown, true), unknown);
    }
}
