use rune::{El, col, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::state::{FEED_ROW_HEIGHT, State};
use crate::ui_kit::{ControlSemantics, focus_ring, icon_button};

#[derive(Clone, Copy)]
struct ReadingActionContext {
    current_status: ReadingStatus,
    theme: ThemeTokens,
}

fn reading_status_label(status: ReadingStatus) -> &'static str {
    match status {
        ReadingStatus::Unread => "Unread",
        ReadingStatus::Read => "Read",
        ReadingStatus::Saved => "Saved",
        ReadingStatus::Hidden => "Hidden",
    }
}

fn source_names(item: &FeedItem) -> String {
    item.source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Keep the row's accessible name tied to the same stable metadata rendered in
/// the row. The selection prefix changes with the state, while the item key
/// remains `item-{id}` for Rune's scroll anchor and virtual row lookup.
fn article_row_label(item: &FeedItem, status: ReadingStatus, selected: bool) -> String {
    let selection = if selected { "Selected article" } else { "Article" };
    format!(
        "{selection} {} · Source: {} · Time: {} · Status: {}",
        item.title,
        source_names(item),
        item.published_at,
        reading_status_label(status),
    )
}

fn reading_action_button(
    item_id: &str,
    action: &str,
    label: &str,
    display: &str,
    status: ReadingStatus,
    context: ReadingActionContext,
) -> El {
    let item_id = item_id.to_owned();
    let ReadingActionContext {
        current_status,
        theme,
    } = context;
    let active = match action {
        "save" => current_status == ReadingStatus::Saved,
        "read" => current_status == ReadingStatus::Read,
        "hide" => current_status == ReadingStatus::Hidden,
        _ => false,
    };
    let semantics = ControlSemantics {
        focusable: true,
        disabled: false,
        selected: active,
        pressed: false,
        loading: false,
    };
    let button = icon_button(
        format!("reading-{action}-{item_id}"),
        display,
        label,
        theme,
        semantics,
    );
    let button = focus_ring(button, theme, active);
    button.on_press(move |state: &mut State| {
        state.set_reading_status(&item_id, status);
    })
}

pub(crate) fn feed_item_row(
    item: &FeedItem,
    selected_id: Option<&str>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let selected = selected_id == Some(item.id.as_str());
    let reading_status = state.reading_status(&item.id);
    let item_id = item.id.clone();
    let item_row = col()
        .key(format!("item-{}", item.id))
        .role("article")
        .label(article_row_label(item, reading_status, selected))
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(FEED_ROW_HEIGHT as f32)
        .gap(4.0)
        .padding(12.0)
        .radius(10.0)
        .border(1.0, theme.separator)
        .fill(if selected { theme.accent } else { theme.card })
        // Selecting a row is local. Opening an external URL remains explicit in
        // the detail rail or keyboard Enter path, so reading actions cannot
        // accidentally navigate away from the workspace.
        .on_press(move |state: &mut State| state.selected_item = Some(item_id.clone()));
    let save_label = if reading_status == ReadingStatus::Saved {
        "Unsave"
    } else {
        "Save"
    };
    let save_status = if reading_status == ReadingStatus::Saved {
        ReadingStatus::Unread
    } else {
        ReadingStatus::Saved
    };
    let read_label = if reading_status == ReadingStatus::Read {
        "Unread"
    } else {
        "Read"
    };
    let read_status = if reading_status == ReadingStatus::Read {
        ReadingStatus::Unread
    } else {
        ReadingStatus::Read
    };
    let hide_label = if reading_status == ReadingStatus::Hidden {
        "Unhide"
    } else {
        "Hide"
    };
    let hide_status = if reading_status == ReadingStatus::Hidden {
        ReadingStatus::Unread
    } else {
        ReadingStatus::Hidden
    };
    let status_label = reading_status_label(reading_status);
    item_row
        .child(
            text(item.title.clone())
                .color(if selected {
                    theme.accent_text
                } else {
                    theme.text
                })
                .wrap_anywhere(),
        )
        .child(
            text(format!(
                "Source: {} · Time: {} · Status: {status_label}",
                source_names(item),
                item.published_at,
            ))
            .color(if selected {
                theme.accent_text
            } else {
                theme.text_secondary
            })
            .wrap_anywhere(),
        )
        .child(
            row()
                .gap(6.0)
                .children([
                    reading_action_button(
                        &item.id,
                        "save",
                        save_label,
                        if reading_status == ReadingStatus::Saved {
                            "★"
                        } else {
                            "☆"
                        },
                        save_status,
                        ReadingActionContext {
                            current_status: reading_status,
                            theme,
                        },
                    ),
                    reading_action_button(
                        &item.id,
                        "read",
                        read_label,
                        "✓",
                        read_status,
                        ReadingActionContext {
                            current_status: reading_status,
                            theme,
                        },
                    ),
                    reading_action_button(
                        &item.id,
                        "hide",
                        hide_label,
                        "×",
                        hide_status,
                        ReadingActionContext {
                            current_status: reading_status,
                            theme,
                        },
                    ),
                ])
                .h(30.0),
        )
}

#[cfg(test)]
#[path = "reading_ui_tests.rs"]
mod tests;
