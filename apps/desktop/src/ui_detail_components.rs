use rune::tok::TextStyle;
use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::feed::safe_external_url;
use crate::state::{State, Workspace};
use crate::ui_kit::{ControlSemantics, icon_button};

const DETAIL_HEADER: TextStyle = TextStyle::new(20.0, 500.0);
const ARTICLE_EYEBROW: TextStyle = TextStyle::new(16.0, 500.0);
const ARTICLE_TITLE: TextStyle = TextStyle::new(42.0, 600.0);
const ARTICLE_META: TextStyle = TextStyle::new(16.0, 400.0);
const ARTICLE_BODY: TextStyle = TextStyle::new(18.0, 400.0);
const ARTICLE_SECTION: TextStyle = TextStyle::new(22.0, 600.0);

fn detail_reading_action_state(
    action: &str,
    current: ReadingStatus,
) -> (ReadingStatus, &'static str, &'static str, bool) {
    match action {
        "save" if current == ReadingStatus::Saved => {
            (ReadingStatus::Unread, "Unsave article", "★", true)
        }
        "save" => (ReadingStatus::Saved, "Save article", "☆", false),
        "read" if current == ReadingStatus::Read => {
            (ReadingStatus::Unread, "Mark unread", "✓", true)
        }
        "read" => (ReadingStatus::Read, "Mark read", "✓", false),
        "hide" if current == ReadingStatus::Hidden => {
            (ReadingStatus::Unread, "Unhide article", "×", true)
        }
        "hide" => (ReadingStatus::Hidden, "Hide article", "×", false),
        _ => (
            ReadingStatus::Unread,
            "Reading action unavailable",
            "·",
            false,
        ),
    }
}

fn detail_reading_action(
    item_id: &str,
    action: &str,
    current: ReadingStatus,
    theme: ThemeTokens,
) -> El {
    let (next_status, label, display, selected) = detail_reading_action_state(action, current);
    let item_id = item_id.to_owned();
    icon_button(
        format!("detail-reading-{action}"),
        display,
        label,
        theme,
        ControlSemantics {
            selected,
            ..ControlSemantics::interactive()
        },
    )
    .on_press(move |state: &mut State| {
        state.set_reading_status(&item_id, next_status);
    })
}

fn detail_bookmark_action(item_id: &str, current: ReadingStatus, theme: ThemeTokens) -> El {
    let (next_status, label, display, selected) = detail_reading_action_state("save", current);
    let item_id = item_id.to_owned();
    icon_button(
        "detail-bookmark",
        display,
        label,
        theme,
        ControlSemantics {
            selected,
            ..ControlSemantics::interactive()
        },
    )
    .on_press(move |state: &mut State| {
        state.set_reading_status(&item_id, next_status);
    })
}

fn detail_open_url(item: &FeedItem) -> Option<&str> {
    safe_external_url(&item.url)
}

fn detail_header(selected_item: Option<&FeedItem>, state: &State, theme: ThemeTokens) -> El {
    let mut actions = row().gap(6.0);
    if let Some(item) = selected_item {
        let status = state.reading_status(&item.id);
        actions = actions.child(detail_bookmark_action(&item.id, status, theme));
        if let Some(url) = detail_open_url(item) {
            actions = actions.child(
                icon_button(
                    "detail-open-article",
                    "↗",
                    "Open selected article",
                    theme,
                    ControlSemantics::interactive(),
                )
                .href(url.to_owned()),
            );
        }
    }
    row()
        .key("article-detail-header")
        .w_full()
        .center_y()
        .justify_between()
        .child(text("Article").font(DETAIL_HEADER).color(theme.text))
        .child(actions)
}

pub(super) fn detail_panel(
    selected_item: Option<&FeedItem>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let mut panel = col()
        .key("article-detail")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .padding(28.0)
        .gap(12.0)
        .radius(0.0)
        .border(0.0, theme.separator)
        .fill(theme.bg)
        .child(detail_header(selected_item, state, theme));
    let Some(item) = selected_item else {
        return panel.child(
            col()
                .key("detail-empty")
                .w_full()
                .padding(12.0)
                .gap(4.0)
                .radius(10.0)
                .border(1.0, theme.separator)
                .fill(theme.card)
                .child(text("Select an article").color(theme.text))
                .child(
                    text("Use Up or Down to inspect source, time and reading actions.")
                        .color(theme.text_secondary)
                        .wrap_anywhere(),
                ),
        );
    };
    let source_names = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let status = state.reading_status(&item.id);
    let status_label = match status {
        ReadingStatus::Unread => "Unread",
        ReadingStatus::Read => "Read",
        ReadingStatus::Saved => "Saved",
        ReadingStatus::Hidden => "Hidden",
    };
    panel = panel
        .child(
            text(format!("Source · {source_names}"))
                .font(ARTICLE_EYEBROW)
                .color(theme.accent)
                .wrap_anywhere(),
        )
        .child(
            text(item.title.clone())
                .font(ARTICLE_TITLE)
                .color(theme.text)
                .wrap_anywhere(),
        )
        .child(
            text("Selected · ready to open")
                .font(ARTICLE_META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            text(format!("Published · {}", item.published_at))
                .font(ARTICLE_META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            text(format!("Article ID · {}", item.id))
                .font(ARTICLE_META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
        .child(
            text(format!("Status · {status_label}"))
                .font(ARTICLE_META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    panel = panel.child(
        col()
            .key("article-preview")
            .w_full()
            .gap(10.0)
            .padding(8.0)
            .child(
                text("Resilience is a property of the entire system, not simply the reliability of its individual components.")
                    .font(ARTICLE_BODY)
                    .color(theme.text_secondary)
                    .wrap_anywhere(),
            )
            .child(
                text("A resilient architecture anticipates failure and preserves essential functionality when operating conditions change.")
                    .font(ARTICLE_BODY)
                    .color(theme.text_secondary)
                    .wrap_anywhere(),
            )
            .child(
                text("Design principles")
                    .font(ARTICLE_SECTION)
                    .color(theme.text),
            )
            .child(el().w_full().h(2.0).fill(theme.separator))
            .child(el().w_full().h(2.0).fill(theme.separator))
            .child(el().w(220.0).h(2.0).fill(theme.separator)),
    );
    let item_id = item.id.clone();
    panel = panel.child(
        row()
            .key("article-reading-toolbar")
            .role("toolbar")
            .label("Reading actions")
            .focusable(false)
            .w_full()
            .gap(6.0)
            .children([
                detail_reading_action(&item_id, "save", status, theme),
                detail_reading_action(&item_id, "read", status, theme),
                detail_reading_action(&item_id, "hide", status, theme),
            ]),
    );
    if state.workspace == Workspace::History {
        if state.history_event_id_for_article(&item.id).is_some() {
            let article_id = item.id.clone();
            panel = panel.child(
                el().key("history-event-load")
                    .role("button")
                    .label("Load registered event detail")
                    .focusable(true)
                    .h(44.0)
                    .w_full()
                    .center()
                    .radius(12.0)
                    .fill(theme.accent)
                    .on_press(move |state: &mut State| {
                        state.begin_history_event_refresh(&article_id)
                    })
                    .child(text("Load event detail").color(theme.accent_text)),
            );
        } else {
            panel = panel.child(
                row()
                    .key("history-event-unavailable")
                    .w_full()
                    .padding(8.0)
                    .radius(8.0)
                    .fill(theme.bg)
                    .child(text("No registered event detail").color(theme.text_secondary)),
            );
        }
    }
    if let Some(url) = safe_external_url(&item.url) {
        panel = panel.child(
            el().key("detail-open")
                .role("button")
                .label("Open selected article")
                .focusable(true)
                .h(44.0)
                .w_full()
                .center()
                .radius(12.0)
                .fill(theme.accent)
                .href(url.to_owned())
                .child(text("↗ Open article").color(theme.accent_text)),
        );
    }
    panel
}

#[cfg(test)]
mod tests {
    use super::{detail_open_url, detail_reading_action_state};
    use siftivra_core::feed::FeedItem;
    use siftivra_core::reading::ReadingStatus;

    #[test]
    fn detail_reading_actions_toggle_the_existing_mutually_exclusive_status() {
        assert_eq!(
            detail_reading_action_state("save", ReadingStatus::Unread),
            (ReadingStatus::Saved, "Save article", "☆", false)
        );
        assert_eq!(
            detail_reading_action_state("save", ReadingStatus::Saved),
            (ReadingStatus::Unread, "Unsave article", "★", true)
        );
        assert_eq!(
            detail_reading_action_state("read", ReadingStatus::Read),
            (ReadingStatus::Unread, "Mark unread", "✓", true)
        );
        assert_eq!(
            detail_reading_action_state("hide", ReadingStatus::Hidden),
            (ReadingStatus::Unread, "Unhide article", "×", true)
        );
    }

    #[test]
    fn detail_open_action_keeps_only_safe_external_urls() {
        let valid = FeedItem::new(
            "article-safe",
            "Safe article",
            "https://example.test/article",
            "2026-12-23T10:00:00Z",
            "engineering",
        );
        let invalid = FeedItem::new(
            "article-unsafe",
            "Unsafe article",
            "javascript:alert(1)",
            "2026-12-23T10:00:00Z",
            "engineering",
        );

        assert_eq!(
            detail_open_url(&valid),
            Some("https://example.test/article")
        );
        assert_eq!(detail_open_url(&invalid), None);
    }
}
