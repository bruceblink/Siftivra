use rune::{El, col, el, row, text};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::{ThemeTokens, typography};
use crate::display_time;
use crate::state::{FEED_ROW_HEIGHT, State};
use crate::ui_kit::{CONTENT_INSET, ControlSemantics, SELECTION_RAIL, button, focus_ring};

const ROW_DIVIDER_WIDTH: f32 = 1.0;
const SAVE_WIDTH: f32 = 62.0;
// Reserve room for 19 digits and separators in the metadata font.
const TIME_WIDTH: f32 = 140.0;
const STATUS_WIDTH: f32 = 48.0;
const MIN_SOURCE_WIDTH: f32 = 40.0;
// Two lines of the row title, matching its 23 point line height.
const TWO_TITLE_LINES: f32 = 46.0;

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
fn article_row_label(
    item: &FeedItem,
    status: ReadingStatus,
    selected: bool,
    published: &str,
) -> String {
    let selection = if selected {
        "Selected article"
    } else {
        "Article"
    };
    format!(
        "{selection} {} · Source: {} · Time: {} · Status: {}",
        item.title,
        source_names(item),
        published,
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
    .size(SAVE_WIDTH, typography::COMPACT_CONTROL_HEIGHT);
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
    row_width: f32,
) -> El {
    let selected = selected_id == Some(item.id.as_str());
    let reading_status = state.article_reading_status(item);
    let published = display_time::published(&item.published_at);
    let item_id = item.id.clone();
    let item_row = row()
        .key(format!("item-{}", item.id))
        .role("article")
        .label(article_row_label(
            item,
            reading_status,
            selected,
            &published,
        ))
        .focusable(true)
        .focus_selected(selected)
        .w_full()
        .h(FEED_ROW_HEIGHT as f32)
        .gap(0.0)
        .radius(0.0)
        .border_sides([0.0, 0.0, ROW_DIVIDER_WIDTH, 0.0], theme.separator)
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
    let save = selected.then(|| {
        reading_action_button(
            item,
            state.reading_scope.clone(),
            "save",
            save_label,
            ReadingStatus::Saved,
            ReadingActionContext {
                current_status: reading_status,
                theme,
            },
        )
    });
    let inner_width = row_width - SELECTION_RAIL - 2.0 * CONTENT_INSET;
    let normal_width =
        TIME_WIDTH + STATUS_WIDTH + SAVE_WIDTH + MIN_SOURCE_WIDTH + 3.0 * typography::CONTROL_GAP;
    let compact = inner_width < normal_width;
    let save_in_title = compact && inner_width < TIME_WIDTH + SAVE_WIDTH + typography::CONTROL_GAP;
    let (title_save, meta_save) = if save_in_title {
        (save, None)
    } else {
        (None, save)
    };
    let title = text(item.title.clone())
        .key(format!("item-title-{}", item.id))
        .font(typography::ROW_TITLE)
        .color(theme.text)
        .wrap_anywhere()
        .max_lines(2)
        .shrink()
        .min_w(0.0)
        .grow(1.0);
    let title = if save_in_title {
        row()
            .w_full()
            .min_h(TWO_TITLE_LINES)
            .gap(typography::CONTROL_GAP)
            .center_y()
            .child(title)
            .children(title_save)
    } else {
        col().w_full().child(title)
    };
    let metadata =
        article_row_metadata(item, &published, reading_status, theme, compact, meta_save);
    let content = col()
        .w_full()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(4.0)
        .px(CONTENT_INSET)
        .py(8.0)
        .child(title)
        .child(metadata);
    // Reserve the selection rail in every row so the text never shifts when selected.
    let item_row = item_row
        .child(
            el().w(SELECTION_RAIL)
                .h(FEED_ROW_HEIGHT as f32 - ROW_DIVIDER_WIDTH)
                .fill(if selected { theme.focus } else { theme.bg }),
        )
        .child(content);
    col().w_full().h(FEED_ROW_HEIGHT as f32).child(item_row)
}

fn article_row_metadata(
    item: &FeedItem,
    published: &str,
    status: ReadingStatus,
    theme: ThemeTokens,
    compact: bool,
    save: Option<El>,
) -> El {
    let sources = source_names(item);
    let full_source = format!("{sources} · {published}");
    let source = text(sources)
        .key(format!("item-meta-source-{}", item.id))
        .label(full_source.clone())
        .help(full_source)
        .font(typography::META)
        .color(theme.text_secondary)
        .shrink()
        .min_w(0.0)
        .truncate();
    let time = text(published)
        .key(format!("item-meta-time-{}", item.id))
        .font(typography::META)
        .color(theme.text_secondary);
    let status = text(reading_status_label(status))
        .key(format!("item-meta-status-{}", item.id))
        .font(typography::META)
        .color(theme.text_secondary);
    let meta = if compact {
        col()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(0.0)
            .child(
                row()
                    .w_full()
                    .gap(typography::CONTROL_GAP)
                    .center_y()
                    .child(source.grow(1.0))
                    .child(status),
            )
            .child(time)
    } else {
        row()
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .gap(typography::CONTROL_GAP)
            .center_y()
            .child(
                row()
                    .grow(1.0)
                    .shrink()
                    .min_w(0.0)
                    .gap(3.0)
                    .center_y()
                    .child(source)
                    .child(text("·").font(typography::META).color(theme.text_secondary))
                    .child(time),
            )
            .child(status)
    };
    row()
        .key(format!("item-metadata-{}", item.id))
        .w_full()
        .min_h(typography::COMPACT_CONTROL_HEIGHT)
        .gap(typography::CONTROL_GAP)
        .center_y()
        .child(meta)
        .children(save)
}

#[cfg(test)]
#[path = "reading_ui_tests.rs"]
mod tests;
