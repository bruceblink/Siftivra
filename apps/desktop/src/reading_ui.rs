use rune::tok;
use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::state::{FEED_ROW_HEIGHT, State};

#[derive(Clone, Copy)]
struct ReadingActionContext {
    current_status: ReadingStatus,
    selected: bool,
    theme: tok::Theme,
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
        selected,
        theme,
    } = context;
    let active = match action {
        "save" => current_status == ReadingStatus::Saved,
        "read" => current_status == ReadingStatus::Read,
        "hide" => current_status == ReadingStatus::Hidden,
        _ => false,
    };
    let button_fill = if selected {
        theme.bg
    } else if action == "save" || active {
        tok::accent(0, true)
    } else {
        theme.bg
    };
    let button_text = if selected || active || action == "save" {
        theme.text
    } else {
        theme.text_secondary
    };
    el()
        .key(format!("reading-{action}-{item_id}"))
        .role("button")
        .label(label.to_owned())
        .focusable(true)
        .size(30.0, 30.0)
        .center()
        .radius(7.0)
        .border(0.0, theme.separator)
        .fill(button_fill)
        .on_press(move |state: &mut State| {
            state.set_reading_status(&item_id, status);
        })
        .child(text(display.to_owned()).color(button_text))
}

pub(crate) fn feed_item_row(
    item: &FeedItem,
    selected_id: Option<&str>,
    state: &State,
    theme: tok::Theme,
) -> El {
    let selected = selected_id == Some(item.id.as_str());
    let reading_status = state.reading_status(&item.id);
    let source_names = item
        .source_ids
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    let item_id = item.id.clone();
    let item_row = col()
        .key(format!("item-{}", item.id))
        .label(format!("Select article {}", item.title))
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(FEED_ROW_HEIGHT as f32)
        .gap(4.0)
        .padding(12.0)
        .radius(10.0)
        .border(1.0, theme.separator)
        .fill(if selected {
            tok::accent(0, true)
        } else {
            theme.card
        })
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
    let status_label = match reading_status {
        ReadingStatus::Unread => "Unread",
        ReadingStatus::Read => "Read",
        ReadingStatus::Saved => "Saved",
        ReadingStatus::Hidden => "Hidden",
    };
    item_row
        .child(
            text(item.title.clone())
                .color(theme.text)
                .wrap_anywhere(),
        )
        .child(
            text(format!(
                "Source: {source_names} · Time: {} · Status: {status_label}",
                item.published_at,
            ))
            .color(if selected {
                theme.text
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
                            selected,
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
                            selected,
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
                            selected,
                            theme,
                        },
                    ),
                ])
                .h(30.0),
        )
}
