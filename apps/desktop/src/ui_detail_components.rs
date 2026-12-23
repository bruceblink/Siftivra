use rune::tok::TextStyle;
use rune::{El, col, icon, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::feed::safe_external_url;
use crate::state::{State, Workspace};
use crate::ui_kit::icons;

use super::ui_geometry::WORKSPACE_HEADER_HEIGHT;

const DETAIL_HEADER: TextStyle = TextStyle::new(20.0, 550.0);
const ARTICLE_SOURCE: TextStyle = TextStyle::new(13.0, 500.0);
const ARTICLE_TITLE: TextStyle = TextStyle::new(32.0, 600.0).lh(40.0);
const ARTICLE_META: TextStyle = TextStyle::new(13.0, 400.0);
const ACTION_TEXT: TextStyle = TextStyle::new(13.0, 500.0);

#[derive(Clone, Copy)]
struct ReadingActionState {
    next_status: ReadingStatus,
    label: &'static str,
    visible_label: &'static str,
    glyph: &'static rune::Icon,
    selected: bool,
}

fn detail_reading_action_state(action: &str, current: ReadingStatus) -> ReadingActionState {
    match action {
        "save" if current == ReadingStatus::Saved => ReadingActionState {
            next_status: ReadingStatus::Unread,
            label: "Unsave article",
            visible_label: "Saved",
            glyph: &icons::BOOKMARK,
            selected: true,
        },
        "save" => ReadingActionState {
            next_status: ReadingStatus::Saved,
            label: "Save article",
            visible_label: "Save",
            glyph: &icons::BOOKMARK,
            selected: false,
        },
        "read" if current == ReadingStatus::Read => ReadingActionState {
            next_status: ReadingStatus::Unread,
            label: "Mark unread",
            visible_label: "Read",
            glyph: &icons::BOOK_OPEN,
            selected: true,
        },
        "read" => ReadingActionState {
            next_status: ReadingStatus::Read,
            label: "Mark read",
            visible_label: "Read",
            glyph: &icons::BOOK_OPEN,
            selected: false,
        },
        "hide" if current == ReadingStatus::Hidden => ReadingActionState {
            next_status: ReadingStatus::Unread,
            label: "Unhide article",
            visible_label: "Hidden",
            glyph: &icons::EYE_OFF,
            selected: true,
        },
        "hide" => ReadingActionState {
            next_status: ReadingStatus::Hidden,
            label: "Hide article",
            visible_label: "Hide",
            glyph: &icons::EYE_OFF,
            selected: false,
        },
        _ => ReadingActionState {
            next_status: ReadingStatus::Unread,
            label: "Reading action unavailable",
            visible_label: "Unavailable",
            glyph: &icons::BOOK_OPEN,
            selected: false,
        },
    }
}

fn detail_reading_action(
    item_id: &str,
    action: &str,
    current: ReadingStatus,
    theme: ThemeTokens,
) -> El {
    let ReadingActionState {
        next_status,
        label,
        visible_label,
        glyph,
        selected,
    } = detail_reading_action_state(action, current);
    let item_id = item_id.to_owned();
    row()
        .key(format!("detail-reading-{action}"))
        .role("button")
        .label(label)
        .focusable(true)
        .focus_selected(selected)
        .a11y_selected(selected)
        .h(36.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(theme.radius.control)
        .border(1.0, theme.separator)
        .fill(if selected {
            theme.selected
        } else {
            theme.surface
        })
        .hover_fill(theme.hover)
        .hover_border(theme.focus)
        .press_fill(theme.press)
        .focus_ring(2.0, 2.0, theme.focus)
        .on_press(move |state: &mut State| {
            state.set_reading_status(&item_id, next_status);
        })
        .child(
            icon(glyph, 14.0)
                .color(if selected {
                    theme.accent
                } else {
                    theme.text_secondary
                })
                .a11y_hidden(),
        )
        .child(text(visible_label).font(ACTION_TEXT).color(theme.text))
}

fn header_icon_action(
    key: &'static str,
    label: &'static str,
    glyph: &'static rune::Icon,
    selected: bool,
    theme: ThemeTokens,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .focus_selected(selected)
        .a11y_selected(selected)
        .size(36.0, 36.0)
        .center()
        .radius(theme.radius.control)
        .border(1.0, theme.separator)
        .fill(if selected {
            theme.selected
        } else {
            theme.surface
        })
        .hover_fill(theme.hover)
        .hover_border(theme.focus)
        .press_fill(theme.press)
        .focus_ring(2.0, 2.0, theme.focus)
        .help(label)
        .child(icon(glyph, 15.0).color(theme.text).a11y_hidden())
}

fn detail_bookmark_action(item_id: &str, current: ReadingStatus, theme: ThemeTokens) -> El {
    let ReadingActionState {
        next_status,
        label,
        glyph,
        selected,
        ..
    } = detail_reading_action_state("save", current);
    let item_id = item_id.to_owned();
    header_icon_action("detail-bookmark", label, glyph, selected, theme).on_press(
        move |state: &mut State| {
            state.set_reading_status(&item_id, next_status);
        },
    )
}

fn detail_open_url(item: &FeedItem) -> Option<&str> {
    safe_external_url(&item.url)
}

fn detail_header(selected: Option<(&FeedItem, ReadingStatus)>, theme: ThemeTokens) -> El {
    let mut actions = row().gap(6.0);
    if let Some((item, status)) = selected {
        actions = actions.child(detail_bookmark_action(&item.id, status, theme));
        if let Some(url) = detail_open_url(item) {
            actions = actions.child(
                header_icon_action(
                    "detail-open-article",
                    "Open selected article",
                    &icons::EXTERNAL_LINK,
                    false,
                    theme,
                )
                .href(url.to_owned()),
            );
        }
    }
    row()
        .key("article-detail-header")
        .w_full()
        .h(WORKSPACE_HEADER_HEIGHT)
        .px(18.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(text("Article").font(DETAIL_HEADER).color(theme.text))
        .child(actions)
}

fn detail_empty_state(theme: ThemeTokens) -> El {
    col()
        .key("detail-empty")
        .w_full()
        .grow(1.0)
        .shrink()
        .min_h(180.0)
        .gap(13.0)
        .center()
        .child(
            icon(&icons::BOOK_OPEN, 32.0)
                .color(theme.text_secondary)
                .a11y_hidden(),
        )
        .child(
            text("Select an article")
                .font(DETAIL_HEADER)
                .color(theme.text),
        )
        .child(
            text("Choose a story from the list, or use ↑ / ↓ to browse.")
                .font(ARTICLE_META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
}

fn article_status(status: ReadingStatus, theme: ThemeTokens) -> El {
    let label = match status {
        ReadingStatus::Unread => "Unread",
        ReadingStatus::Read => "Read",
        ReadingStatus::Saved => "Saved",
        ReadingStatus::Hidden => "Hidden",
    };
    row()
        .key("article-reading-status")
        .h(28.0)
        .w(76.0)
        .px(9.0)
        .gap(6.0)
        .center()
        .radius(theme.radius.control)
        .fill(theme.selected)
        .child(text(label).font(ARTICLE_META).color(theme.text))
}

fn article_metadata(item: &FeedItem, status: ReadingStatus, theme: ThemeTokens) -> El {
    col()
        .key("article-preview")
        .w_full()
        .gap(10.0)
        .padding(14.0)
        .radius(theme.radius.surface)
        .border(1.0, theme.separator)
        .fill(theme.surface)
        .child(article_status(status, theme))
        .child(
            col()
                .key("article-published-row")
                .w_full()
                .gap(2.0)
                .child(
                    text("Published")
                        .font(ARTICLE_META)
                        .color(theme.text_secondary),
                )
                .child(
                    text(&item.published_at)
                        .font(ARTICLE_META)
                        .color(theme.text)
                        .wrap_anywhere(),
                ),
        )
        .child(
            text(format!("Article ID · {}", item.id))
                .font(TextStyle::new(12.0, 400.0))
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
}

fn history_event_action(item: &FeedItem, state: &State, theme: ThemeTokens) -> Option<El> {
    if state.workspace != Workspace::History {
        return None;
    }
    if state.history_event_id_for_article(&item.id).is_some() {
        let article_id = item.id.clone();
        Some(
            row()
                .key("history-event-load")
                .role("button")
                .label("Load registered event detail")
                .focusable(true)
                .h(36.0)
                .px(10.0)
                .gap(7.0)
                .center_y()
                .radius(theme.radius.control)
                .border(1.0, theme.separator)
                .fill(theme.surface)
                .hover_fill(theme.hover)
                .hover_border(theme.focus)
                .press_fill(theme.press)
                .focus_ring(2.0, 2.0, theme.focus)
                .on_press(move |state: &mut State| {
                    state.begin_history_event_refresh(&article_id);
                })
                .child(
                    icon(&icons::HISTORY, 14.0)
                        .color(theme.text_secondary)
                        .a11y_hidden(),
                )
                .child(
                    text("Load registered event detail")
                        .font(ACTION_TEXT)
                        .color(theme.text),
                ),
        )
    } else {
        Some(
            row()
                .key("history-event-unavailable")
                .w_full()
                .gap(8.0)
                .padding(10.0)
                .radius(theme.radius.control)
                .fill(theme.card)
                .child(
                    icon(&icons::HISTORY, 14.0)
                        .color(theme.text_secondary)
                        .a11y_hidden(),
                )
                .child(
                    text("No registered event detail")
                        .font(ARTICLE_META)
                        .color(theme.text_secondary),
                ),
        )
    }
}

fn detail_open_action(item: &FeedItem, theme: ThemeTokens) -> Option<El> {
    let url = detail_open_url(item)?;
    Some(
        row()
            .key("detail-open")
            .role("button")
            .label("Open selected article")
            .focusable(true)
            .w_full()
            .h(38.0)
            .px(12.0)
            .gap(8.0)
            .center_y()
            .radius(theme.radius.control)
            .border(1.0, theme.separator)
            .fill(theme.surface)
            .hover_fill(theme.hover)
            .hover_border(theme.focus)
            .press_fill(theme.press)
            .focus_ring(2.0, 2.0, theme.focus)
            .href(url.to_owned())
            .child(
                icon(&icons::EXTERNAL_LINK, 14.0)
                    .color(theme.accent)
                    .a11y_hidden(),
            )
            .child(text("Open article").font(ACTION_TEXT).color(theme.accent)),
    )
}

fn reading_actions(item_id: &str, status: ReadingStatus, theme: ThemeTokens) -> El {
    let controls = [
        detail_reading_action(item_id, "save", status, theme),
        detail_reading_action(item_id, "read", status, theme),
        detail_reading_action(item_id, "hide", status, theme),
    ];
    row()
        .key("article-reading-toolbar")
        .role("toolbar")
        .label("Reading actions")
        .focusable(false)
        .w_full()
        .gap(6.0)
        .children(controls)
}

pub(super) fn detail_panel(
    selected_item: Option<&FeedItem>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let selected = selected_item.map(|item| (item, state.reading_status(&item.id)));
    let panel = col()
        .key("article-detail")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .fill(theme.bg)
        .child(detail_header(selected, theme));
    let Some((item, status)) = selected else {
        return panel.child(
            col()
                .key("article-detail-content")
                .w_full()
                .grow(1.0)
                .min_w(0.0)
                .padding(18.0)
                .gap(15.0)
                .child(detail_empty_state(theme)),
        );
    };
    let sources = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let mut content = col()
        .key("article-detail-content")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .padding(18.0)
        .gap(15.0)
        .child(
            text(sources)
                .font(ARTICLE_SOURCE)
                .color(theme.accent)
                .wrap_anywhere(),
        )
        .child(
            text(item.title.clone())
                .font(ARTICLE_TITLE)
                .color(theme.text)
                .wrap_anywhere(),
        );
    if let Some(action) = history_event_action(item, state, theme) {
        content = content.child(action);
    }
    if let Some(action) = detail_open_action(item, theme) {
        content = content.child(action);
    }
    panel.child(
        content
            .child(reading_actions(&item.id, status, theme))
            .child(article_metadata(item, status, theme)),
    )
}
#[cfg(test)]
mod tests {
    use super::{ReadingActionState, detail_open_url, detail_reading_action_state};
    use siftivra_core::feed::FeedItem;
    use siftivra_core::reading::ReadingStatus;

    struct ExpectedReadingAction {
        next_status: ReadingStatus,
        label: &'static str,
        visible_label: &'static str,
        glyph_name: &'static str,
        selected: bool,
    }

    fn assert_action_state(actual: ReadingActionState, expected: ExpectedReadingAction) {
        assert_eq!(actual.next_status, expected.next_status);
        assert_eq!(actual.label, expected.label);
        assert_eq!(actual.visible_label, expected.visible_label);
        assert_eq!(actual.glyph.name, expected.glyph_name);
        assert_eq!(actual.selected, expected.selected);
    }

    #[test]
    fn detail_reading_actions_toggle_the_existing_mutually_exclusive_status() {
        assert_action_state(
            detail_reading_action_state("save", ReadingStatus::Unread),
            ExpectedReadingAction {
                next_status: ReadingStatus::Saved,
                label: "Save article",
                visible_label: "Save",
                glyph_name: "lucide-bookmark",
                selected: false,
            },
        );
        assert_action_state(
            detail_reading_action_state("save", ReadingStatus::Saved),
            ExpectedReadingAction {
                next_status: ReadingStatus::Unread,
                label: "Unsave article",
                visible_label: "Saved",
                glyph_name: "lucide-bookmark",
                selected: true,
            },
        );
        assert_action_state(
            detail_reading_action_state("read", ReadingStatus::Read),
            ExpectedReadingAction {
                next_status: ReadingStatus::Unread,
                label: "Mark unread",
                visible_label: "Read",
                glyph_name: "lucide-book-open",
                selected: true,
            },
        );
        assert_action_state(
            detail_reading_action_state("hide", ReadingStatus::Hidden),
            ExpectedReadingAction {
                next_status: ReadingStatus::Unread,
                label: "Unhide article",
                visible_label: "Hidden",
                glyph_name: "lucide-eye-off",
                selected: true,
            },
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
