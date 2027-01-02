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
    .on_input_change(|s: &mut State, _| s.briefing.feed_permission = None);

    // RSS and Atom share the same address rules. This is not a format decision.
    let valid = CrawlerEndpoint::new("draft", "feed", address, CrawlerSourceKind::Rss).is_ok();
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
    } else if let Some(checked) = &state.briefing.feed_permission {
        if let Ok(bound) = checked
            && target(&state.briefing).as_ref() == Some(bound)
        {
            (
                "briefing-feed-approved",
                "Source permitted at last check. No feed has been fetched.",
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
    } else if valid {
        panel = panel.child(button(
            "briefing-feed-check",
            "Check source permission",
            false,
            theme,
            |s| {
                // Display only. A later preview must check rights again at read time.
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
                s.briefing.feed_permission = None;
            },
        ))
    }
}
