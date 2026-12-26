use rune::tok::TextStyle;
use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::ThemeTokens;
use crate::state::{FEED_ROW_HEIGHT, State};
use crate::ui_kit::{ControlSemantics, button, focus_ring};

const ROW_METADATA_STYLE: TextStyle = TextStyle::new(12.0, 400.0);
const ROW_TITLE_STYLE: TextStyle = TextStyle::new(16.0, 600.0);
const ROW_SUBTITLE_STYLE: TextStyle = TextStyle::new(11.5, 400.0);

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

fn row_subtitle(item: &FeedItem) -> &'static str {
    if item
        .source_ids
        .iter()
        .any(|source| source.contains("hackernews"))
    {
        "Distributed systems"
    } else if item
        .source_ids
        .iter()
        .any(|source| source.contains("rust-blog"))
    {
        "Language and tooling"
    } else if item
        .source_ids
        .iter()
        .any(|source| source.contains("github"))
    {
        "Release and source updates"
    } else {
        "Engineering and reliability"
    }
}

/// Keep the row's accessible name tied to the same stable metadata rendered in
/// the row. The selection prefix changes with the state, while the item key
/// remains `item-{id}` for Rune's scroll anchor and virtual row lookup.
fn article_row_label(item: &FeedItem, status: ReadingStatus, selected: bool) -> String {
    let selection = if selected {
        "Selected article"
    } else {
        "Article"
    };
    format!(
        "{selection} {} · Source: {} · Time: {} · Status: {}",
        item.title,
        source_names(item),
        item.published_at,
        reading_status_label(status),
    )
}

fn reading_action_button(
    item: &FeedItem,
    scope: siftivra_core::reading::ReadingScope,
    action: &str,
    label: &str,
    action_status: ReadingStatus,
    context: ReadingActionContext,
) -> El {
    let item_id = item.id.clone();
    let item = item.clone();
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
    let button = button(
        format!("reading-{action}-{item_id}"),
        label,
        theme,
        semantics,
    )
    .size(88.0, 32.0);
    let button = focus_ring(button, theme, active);
    button.on_press(move |state: &mut State| {
        state.toggle_article_reading_in_scope(&item, &scope, action_status);
    })
}

pub(crate) fn feed_item_row(
    item: &FeedItem,
    selected_id: Option<&str>,
    state: &State,
    theme: ThemeTokens,
) -> El {
    let selected = selected_id == Some(item.id.as_str());
    let reading_status = state.article_reading_status(item);
    let item_id = item.id.clone();
    let item_row = row()
        .key(format!("item-{}", item.id))
        .role("article")
        .label(article_row_label(item, reading_status, selected))
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(FEED_ROW_HEIGHT as f32)
        .gap(0.0)
        .radius(0.0)
        .fill(if selected { theme.selected } else { theme.bg })
        // Selecting a row is local. Opening an external URL remains explicit in
        // the detail rail or keyboard Enter path, so reading actions cannot
        // accidentally navigate away from the workspace.
        .on_press(move |state: &mut State| {
            state.clear_event_article_selection();
            state.selected_item = Some(item_id.clone());
        });
    let save_label = if state.article_action_active(item, ReadingStatus::Saved) {
        "Unsave"
    } else {
        "Save"
    };
    let status_label = reading_status_label(reading_status);
    let content = col().w_full().grow(1.0).shrink().min_w(0.0);
    let mut metadata_row = row().w_full().h(32.0).gap(6.0).center_y().child(
        text(format!(
            "{} · {} · {status_label}",
            source_names(item),
            item.published_at,
        ))
        .grow(1.0)
        .font(ROW_METADATA_STYLE)
        .color(theme.text_secondary)
        .shrink()
        .min_w(0.0)
        .truncate(),
    );
    if selected {
        metadata_row = metadata_row.child(reading_action_button(
            item,
            state.reading_scope.clone(),
            "save",
            save_label,
            ReadingStatus::Saved,
            ReadingActionContext {
                current_status: reading_status,
                theme,
            },
        ));
    }
    let content = content
        .gap(2.0)
        .px(10.0)
        .py(6.0)
        .child(metadata_row)
        .child(
            text(item.title.clone())
                .font(ROW_TITLE_STYLE)
                .color(theme.text)
                .wrap_anywhere()
                .max_lines(2),
        )
        .child(
            text(row_subtitle(item))
                .font(ROW_SUBTITLE_STYLE)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    let item_row = if selected {
        item_row
            .child(el().w(3.0).h_full().fill(theme.focus))
            .child(content)
    } else {
        item_row.child(content)
    };
    col()
        .w_full()
        .h(FEED_ROW_HEIGHT as f32)
        .child(item_row)
        .child(el().w_full().h(1.0).fill(theme.separator))
}

#[cfg(test)]
#[path = "reading_ui_tests.rs"]
mod tests;
