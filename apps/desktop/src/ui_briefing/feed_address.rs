//! A transient address draft. Syntax checks do not grant source rights or schedule reads.
use super::{State, ThemeTokens, button, eyebrow, notice, typography};
use rune::{El, TextEdit, col};
use siftivra_crawler::{CrawlerEndpoint, CrawlerSourceKind};

use crate::briefing::{BriefingState, CheckedFeed};

fn target(draft: &BriefingState) -> Option<CheckedFeed> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?;
    let registry = &draft.feed_registry;
    let endpoint = registry.preview_target(
        draft.feed_address.text.trim(),
        now.as_millis().try_into().ok()?,
    )?;
    Some(CheckedFeed {
        source: endpoint.source_id().to_owned(),
        endpoint: endpoint.endpoint_id().to_owned(),
        revision: registry.source(endpoint.source_id())?.policy_revision(),
    })
}

pub(super) fn editor(state: &State, theme: ThemeTokens) -> El {
    let empty = !state.briefing.feed_registry.has_registered_sources();
    let edit = &state.briefing.feed_address;
    let address = edit.text.trim();
    let input = crate::ui_kit::text_field(
        edit,
        typography::BODY,
        "briefing-feed-address",
        "RSS or Atom address",
        "https://example.org/feed.xml",
        theme,
    )
    .w_full()
    .h(typography::CONTROL_HEIGHT)
    .px(10.0)
    .color(theme.text)
    .radius(theme.radius.control)
    .border(1.0, theme.necessary_control_border)
    .fill(theme.card)
    .on_edit(|s: &mut State| &mut s.briefing.feed_address)
    .on_input_change(|s: &mut State, _| s.briefing.clear_preview());

    // RSS and Atom share the same address rules. This is not a format decision.
    let valid = CrawlerEndpoint::new("draft", "feed", address, CrawlerSourceKind::Rss).is_ok();
    let approved = state
        .briefing
        .feed_permission
        .as_ref()
        .and_then(|v| v.as_ref().ok())
        .filter(|bound| target(&state.briefing).as_ref() == Some(*bound));
    let (key, message) = if address.is_empty() {
        (
            "briefing-feed-empty",
            if empty {
                "You can check the address format here. Nothing is fetched or saved."
            } else {
                "Enter a public HTTPS feed address. Nothing is fetched or saved as you type."
            },
        )
    } else if !valid {
        (
            "briefing-feed-invalid",
            "Use a public HTTPS address without credentials. No request was sent.",
        )
    } else if empty {
        (
            "briefing-feed-valid",
            "Address format accepted. No request was sent.",
        )
    } else if state.briefing.feed_permission.is_some() {
        if approved.is_some() {
            (
                "briefing-feed-approved",
                "Source permitted. Previewing does not subscribe you.",
            )
        } else {
            (
                "briefing-feed-unavailable",
                "Feed permission unavailable or changed. Check the address and retry.",
            )
        }
    } else {
        (
            "briefing-feed-valid",
            "Address format accepted. Source permission and feed contents have not been checked.",
        )
    };
    let mut panel = col()
        .key("briefing-no-subscriptions")
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(10.0)
        .child(eyebrow("RSS or Atom address", theme))
        .child(input)
        .child(notice(key, message, theme));
    if empty {
        panel = panel.child(notice(
            "briefing-catalog-empty",
            "No sources are configured. Feed previews are unavailable until a source is added to the catalog.",
            theme,
        ));
    } else if let Some(bound) = approved {
        panel = panel.child(preview_panel(state, bound, theme));
    } else if valid {
        panel = panel.child(button(
            "briefing-feed-check",
            "Check source permission",
            false,
            theme,
            |s| {
                s.briefing.clear_preview();
                s.briefing.feed_permission = Some(target(&s.briefing).ok_or(()));
            },
        ));
    }
    if edit.text.is_empty() {
        panel
    } else {
        panel.child(button(
            "briefing-feed-clear",
            "Clear address",
            false,
            theme,
            |s| {
                s.briefing.feed_address = TextEdit::new("");
                s.briefing.clear_preview();
            },
        ))
    }
}

fn preview_panel(state: &State, bound: &CheckedFeed, theme: ThemeTokens) -> El {
    let draft = &state.briefing;
    let mut panel = col().w_full().gap(8.);
    if draft.preview.is_some() && draft.preview_status.is_none() {
        return panel
            .child(notice(
                "briefing-preview-loading",
                "Reading the feed…",
                theme,
            ))
            .child(button(
                "briefing-preview-cancel",
                "Cancel preview",
                false,
                theme,
                |s| s.briefing.clear_preview(),
            ));
    }
    if let Some(status) = draft.preview_status {
        use siftivra_crawler::CrawlerOutcome;
        let outcome = draft.preview.as_ref().and_then(|p| p.outcome());
        let (key, message) = match (status, outcome) {
            (Ok(()), Some(CrawlerOutcome::Parsed { batch })) => {
                let label = draft
                    .feed_registry
                    .source(&bound.source)
                    .map_or("Feed", |s| s.label());
                let sample = batch
                    .items
                    .first()
                    .map_or("No articles yet", |entry| entry.item.title.as_str());
                (
                    "briefing-preview-ready",
                    format!("{label} · {} items · {sample}", batch.items.len()),
                )
            }
            (Err("busy"), _) => (
                "briefing-preview-busy",
                "Preview unavailable. Try again shortly.".to_owned(),
            ),
            (_, Some(CrawlerOutcome::InvalidPayload { .. })) => (
                "briefing-preview-invalid",
                "Could not parse this RSS or Atom feed.".to_owned(),
            ),
            _ => (
                "briefing-preview-failed",
                "Could not read this feed. Check the source or retry.".to_owned(),
            ),
        };
        panel = panel.child(notice(key, &message, theme));
    }
    panel.child(button(
        "briefing-feed-preview",
        if draft.preview_status.is_some() {
            "Retry preview"
        } else {
            "Preview feed"
        },
        false,
        theme,
        start_preview,
    ))
}

fn start_preview(state: &mut State) {
    let draft = &mut state.briefing;
    let Some(bound) = target(draft) else {
        draft.clear_preview();
        return;
    };
    if draft.feed_permission.as_ref().and_then(|r| r.as_ref().ok()) != Some(&bound) {
        draft.clear_preview();
        return;
    }
    draft.preview = None;
    draft.preview_status = None;
    match crate::crawler_worker::preview::PreviewTask::read_feed(
        state.crawler_supervisor.clone(),
        draft.feed_registry.clone(),
        bound.source,
        bound.endpoint,
    ) {
        Ok(task) => draft.preview = Some(task),
        Err(_) => draft.preview_status = Some(Err("busy")),
    }
}
