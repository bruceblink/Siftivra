//! A transient address draft. Syntax checks do not grant source rights or schedule reads.
use super::{State, ThemeTokens, button, eyebrow, notice, typography};
use rune::{El, TextEdit, col};
use siftivra_crawler::{CrawlerEndpoint, CrawlerSourceKind};

pub(super) fn editor(state: &State, theme: ThemeTokens) -> El {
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
    .on_edit(|s: &mut State| &mut s.briefing.feed_address);

    // RSS and Atom share the same address rules. This is not a format decision.
    let (key, message) = if address.is_empty() {
        (
            "briefing-feed-empty",
            "Enter a public HTTPS feed address. Nothing is fetched or saved as you type.",
        )
    } else if CrawlerEndpoint::new("draft", "feed", address, CrawlerSourceKind::Rss).is_err() {
        (
            "briefing-feed-invalid",
            "Use a public HTTPS address without credentials. No request was sent.",
        )
    } else {
        (
            "briefing-feed-valid",
            "Address format accepted. Source permission and feed contents have not been checked.",
        )
    };
    let panel = col()
        .key("briefing-no-subscriptions")
        .w_full()
        .min_w(0.0)
        .padding(12.0)
        .gap(10.0)
        .child(eyebrow("RSS or Atom address", theme))
        .child(input)
        .child(notice(key, message, theme));
    if edit.text.is_empty() {
        panel
    } else {
        panel.child(button(
            "briefing-feed-clear",
            "Clear address",
            false,
            theme,
            |s| s.briefing.feed_address = TextEdit::new(""),
        ))
    }
}
