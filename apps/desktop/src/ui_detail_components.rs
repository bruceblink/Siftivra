use rune::{El, col, icon, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::{ThemeTokens, typography};
use crate::feed::safe_external_url;
use crate::state::{State, Workspace};
use crate::ui_kit::{CONTENT_INSET, SECONDARY_INSET, icons, inspector_action, inspector_card};

use super::ui_geometry::WORKSPACE_HEADER_HEIGHT;

const DETAIL_HEADER: rune::tok::TextStyle = typography::PAGE_TITLE;
const ARTICLE_SOURCE: rune::tok::TextStyle = typography::CAPTION;
const ARTICLE_TITLE: rune::tok::TextStyle = typography::PANEL_TITLE;
const ARTICLE_META: rune::tok::TextStyle = typography::META;
const ACTION_TEXT: rune::tok::TextStyle = typography::ACTION;

#[derive(Clone, Copy)]
struct ReadingActionState {
    next_status: ReadingStatus,
    label: &'static str,
    visible_label: &'static str,
    glyph: &'static rune::Icon,
    selected: bool,
}

fn action_current(state: &State, item: &FeedItem, action: ReadingStatus) -> ReadingStatus {
    if state.article_action_active(item, action) {
        action
    } else {
        ReadingStatus::Unread
    }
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
    item: &FeedItem,
    scope: siftivra_core::reading::ReadingScope,
    action: &str,
    current: ReadingStatus,
    reading_actions_enabled: bool,
    theme: ThemeTokens,
) -> El {
    let ReadingActionState {
        next_status,
        label,
        visible_label,
        glyph,
        selected,
    } = detail_reading_action_state(action, current);
    let item = item.clone();
    let action_status = match action {
        "save" => ReadingStatus::Saved,
        "read" => ReadingStatus::Read,
        "hide" => ReadingStatus::Hidden,
        _ => next_status,
    };
    inspector_action(
        format!("detail-reading-{action}"),
        label,
        visible_label,
        Some(glyph),
        selected,
        false,
        theme,
    )
    .center()
    .disabled(!reading_actions_enabled)
    .on_press(move |state: &mut State| {
        state.toggle_article_reading_in_scope(&item, &scope, action_status);
    })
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
        .size(typography::CONTROL_HEIGHT, typography::CONTROL_HEIGHT)
        .center()
        .radius(theme.radius.control)
        .border(1.0, theme.control_border)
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

fn detail_bookmark_action(
    item: &FeedItem,
    scope: siftivra_core::reading::ReadingScope,
    current: ReadingStatus,
    reading_actions_enabled: bool,
    theme: ThemeTokens,
) -> El {
    let ReadingActionState {
        next_status,
        label,
        glyph,
        selected,
        ..
    } = detail_reading_action_state("save", current);
    let item = item.clone();
    header_icon_action("detail-bookmark", label, glyph, selected, theme)
        .disabled(!reading_actions_enabled)
        .on_press(move |state: &mut State| {
            let _ = next_status;
            state.toggle_article_reading_in_scope(&item, &scope, ReadingStatus::Saved);
        })
}

fn detail_open_url(item: &FeedItem) -> Option<&str> {
    safe_external_url(&item.url)
}

pub(super) fn detail_header(
    selected: Option<(&FeedItem, ReadingStatus)>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let mut actions = row().gap(6.0);
    if let Some((item, _)) = selected {
        actions = actions.child(detail_bookmark_action(
            item,
            state.reading_scope.clone(),
            action_current(state, item, ReadingStatus::Saved),
            state.reading_actions_enabled(),
            theme,
        ));
        let later = state.article_later_at(item).is_some();
        let label = if later {
            "Remove article from Read later"
        } else {
            "Read article later"
        };
        let scope = state.reading_scope.clone();
        let later_item = item.clone();
        actions = actions.child(
            header_icon_action("detail-later", label, &icons::LATER, later, theme)
                .disabled(!state.reading_actions_enabled())
                .on_press(move |state: &mut State| {
                    state.toggle_article_later_in_scope(&later_item, &scope);
                }),
        );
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
        .px(CONTENT_INSET)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(
            text("Article")
                .key("article-header-title")
                .font(DETAIL_HEADER)
                .color(theme.text),
        )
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

fn article_metadata(
    item: &FeedItem,
    status: ReadingStatus,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let published = if item.published_at.trim().is_empty() {
        "unknown"
    } else {
        &item.published_at
    };
    let mut card = inspector_card("article-preview", theme)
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
                    text(published)
                        .font(ARTICLE_META)
                        .color(theme.text)
                        .wrap_anywhere(),
                ),
        );
    if let Some(id) = state.article_display_id(item) {
        card = card.child(
            text(format!("Article ID · {id}"))
                .font(typography::META)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    card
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
                .w_full()
                .h(typography::CONTROL_HEIGHT)
                .px(SECONDARY_INSET)
                .gap(typography::CONTROL_GAP)
                .center()
                .radius(theme.radius.control)
                .border(if theme.dark { 1.0 } else { 0.0 }, theme.separator)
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
                        .color(if theme.dark { theme.text } else { theme.accent }),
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
            .h(typography::CONTROL_HEIGHT)
            .px(12.0)
            .gap(typography::CONTROL_GAP)
            .center()
            .radius(theme.radius.control)
            .border(if theme.dark { 1.0 } else { 0.0 }, theme.separator)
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

pub(super) fn reading_actions(item: &FeedItem, state: &State, theme: ThemeTokens) -> El {
    let controls = [
        detail_reading_action(
            item,
            state.reading_scope.clone(),
            "save",
            action_current(state, item, ReadingStatus::Saved),
            state.reading_actions_enabled(),
            theme,
        ),
        detail_reading_action(
            item,
            state.reading_scope.clone(),
            "read",
            action_current(state, item, ReadingStatus::Read),
            state.reading_actions_enabled(),
            theme,
        ),
        detail_reading_action(
            item,
            state.reading_scope.clone(),
            "hide",
            action_current(state, item, ReadingStatus::Hidden),
            state.reading_actions_enabled(),
            theme,
        ),
    ];
    row()
        .key("article-reading-toolbar")
        .role("toolbar")
        .label("Reading actions")
        .focusable(false)
        .w_full()
        .gap(typography::CONTROL_GAP)
        .children(controls.map(|control| control.grow(1.0).shrink().min_w(0.0)))
}

fn reading_persistence_label(item_id: &str, state: &State) -> Option<&'static str> {
    let key = (state.reading_scope.clone(), item_id.to_owned());
    if let Some(update) = state.reading_pending_updates.get(&key) {
        return Some(if update.durably_queued {
            "Durably queued"
        } else {
            "Saving"
        });
    }
    if state.reading_outbox_pending.contains_key(&key) {
        return Some("Durably queued");
    }
    state
        .reading_persistence_error
        .as_ref()
        .map(|_| "Reading state needs attention")
}

pub(super) fn detail_content(
    selected_item: Option<&FeedItem>,
    state: &State,
    theme: ThemeTokens,
    fill_available_space: bool,
) -> El {
    let selected = selected_item.map(|item| (item, state.article_reading_status(item)));
    let mut content = col()
        .key("article-detail-content")
        .w_full()
        .min_w(0.0)
        .padding(CONTENT_INSET)
        .gap(typography::CONTENT_GAP);
    if fill_available_space {
        content = content.grow(1.0);
    }

    let Some((item, status)) = selected else {
        return content.child(
            col()
                .w_full()
                .grow(1.0)
                .px(SECONDARY_INSET)
                .child(detail_empty_state(theme)),
        );
    };

    let sources = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    content = content
        .child(
            col().w_full().px(SECONDARY_INSET).child(
                text(sources)
                    .key("article-content-source")
                    .font(ARTICLE_SOURCE)
                    .color(theme.accent)
                    .wrap_anywhere(),
            ),
        )
        .child(
            text(item.title.clone())
                .key("article-content-title")
                .font(ARTICLE_TITLE)
                .color(theme.text)
                .wrap_anywhere(),
        );
    if let Some(action) = history_event_action(item, state, theme) {
        content = content.child(secondary_content(action));
    }
    if let Some(action) = detail_open_action(item, theme) {
        content = content.child(secondary_content(action));
    }
    content = content.child(secondary_content(reading_actions(item, state, theme)));
    if let Some(label) = reading_persistence_label(&item.id, state) {
        content = content.child(secondary_content(
            text(label).font(ARTICLE_META).color(theme.text_secondary),
        ));
    }
    content.child(secondary_content(article_metadata(
        item, status, state, theme,
    )))
}

fn secondary_content(content: El) -> El {
    col().w_full().min_w(0.0).px(SECONDARY_INSET).child(content)
}

pub(super) fn detail_panel(
    selected_item: Option<&FeedItem>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let selected = selected_item.map(|item| (item, state.article_reading_status(item)));
    let panel = col()
        .key("article-detail")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .fill(theme.bg)
        .child(detail_header(selected, state, theme));
    panel.child(detail_content(selected_item, state, theme, true))
}
#[cfg(test)]
#[path = "ui_detail_components_tests.rs"]
mod tests;
