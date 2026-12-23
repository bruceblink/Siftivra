use super::filtered_items_for_state;
use crate::design_system::ThemeTokens;
use crate::feed::FeedStatus;
use crate::reading_ui::feed_item_row;
use crate::state::{FEED_ROW_HEIGHT, PersistenceState, State, Workspace};
use crate::ui_kit::{
    ControlSemantics, NoticeTone, icon_button, status_notice as kit_status_notice, text_field,
};
use rune::tok;
use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, row, text};
use siftivra_core::feed::FeedItem;
use std::sync::Arc;
#[path = "ui_components.rs"]
mod ui_components;
#[path = "ui_detail_components.rs"]
mod ui_detail_components;
#[path = "ui_geometry.rs"]
mod ui_geometry;
#[path = "ui_sidebar.rs"]
mod ui_sidebar;
use ui_components::{
    hero_panel, history_event_panel, pill, reading_summary, summary_panel, workspace_copy,
};
use ui_detail_components::detail_panel;
use ui_geometry::{
    MAIN_PADDING, ResponsiveGeometry, WORKSPACE_GAP, responsive_geometry, toolbar_stacks,
};
use ui_sidebar::sidebar;
fn visible_items_for_view(state: &State) -> Arc<Vec<FeedItem>> {
    Arc::new(
        filtered_items_for_state(state)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}
fn filter_status(state: &State, visible_count: usize) -> String {
    let reading_persistence_status =
        bounded_error_suffix(state.reading_persistence_error.as_deref());
    let history_persistence_status =
        bounded_error_suffix(state.history_persistence_error.as_deref());
    format!(
        "Showing {visible_count} · source: {} · saved: {}{reading_persistence_status}{history_persistence_status}",
        state.selected_source_name(),
        state.saved_count(),
    )
}
fn bounded_error_suffix(error: Option<&str>) -> String {
    const MAX_ERROR_CHARS: usize = 24;
    let Some(error) = error else {
        return String::new();
    };
    let mut chars = error.chars();
    let bounded = chars.by_ref().take(MAX_ERROR_CHARS).collect::<String>();
    let suffix = if chars.next().is_some() {
        format!("{bounded}…")
    } else {
        bounded
    };
    format!(" · {suffix}")
}
fn status_notice_label(state: &State) -> Option<(&'static str, String)> {
    let category = match &state.status {
        FeedStatus::RemoteLoading
        | FeedStatus::RemoteSourcesLoading
        | FeedStatus::HistoryLoading
        | FeedStatus::HistoryEventLoading => "Loading",
        FeedStatus::Error(_)
        | FeedStatus::RemoteError(_)
        | FeedStatus::RemoteSourcesError(_)
        | FeedStatus::HistoryError(_)
        | FeedStatus::HistoryEventError(_) => "Error",
        FeedStatus::RemoteDegraded(_) => "Partial",
        FeedStatus::Stale => "Stale",
        _ => return None,
    };
    Some((category, status_message(state)))
}

fn status_message(state: &State) -> String {
    match &state.status {
        FeedStatus::RemoteDegraded(degraded) => {
            degraded.label_with_previous_feed_retained(!state.feed_items.is_empty())
        }
        status => status.label(),
    }
}

fn empty_state_label(state: &State) -> Option<&'static str> {
    let search_active = !state.filter_text.text.trim().is_empty();
    let source_active = state.selected_source != crate::feed::ALL_SOURCES;

    match state.workspace {
        Workspace::ReadingList => {
            return Some(if search_active || source_active {
                "No saved articles match the current source and search."
            } else {
                "No saved items yet. Use Save on a Feed row to build this list."
            });
        }
        Workspace::Hidden => {
            return Some(if search_active || source_active {
                "No hidden articles match the current source and search."
            } else {
                "No hidden items. Hidden rows can be restored from this workspace."
            });
        }
        _ => {}
    }

    if state.feed_items.is_empty() {
        return match (&state.workspace, &state.status) {
            (Workspace::History, FeedStatus::HistoryLoading | FeedStatus::HistoryEventLoading)
            | (
                Workspace::Feed | Workspace::Discover,
                FeedStatus::RemoteLoading | FeedStatus::RemoteSourcesLoading,
            ) => None,
            (Workspace::History, FeedStatus::HistoryError(_)) => {
                Some("The history request failed before any articles were available.")
            }
            (Workspace::History, FeedStatus::HistoryRefreshed) => {
                Some("No articles matched the history query.")
            }
            (Workspace::History, _) => {
                Some("No history results yet. Enter a query and search the selected service.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::Idle) => {
                Some("No articles yet. Refresh the local fixture or connect to a service.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::Refreshed) => {
                Some("No articles are available in the local feed.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::Error(_)) => {
                Some("The local feed could not be loaded. Check the error above.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::RemoteRefreshed) => {
                Some("The selected service returned no articles.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::RemoteError(_)) => {
                Some("No earlier articles are available while the service request is failing.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::RemoteDegraded(_)) => {
                Some("The service returned a partial response. No earlier articles are available.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::Stale) => {
                Some("No cached articles are available. Refresh the service to load articles.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::RemoteSourcesRefreshed) => {
                Some("No articles are available in this workspace yet.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::RemoteSourcesError(_)) => {
                Some("No articles are available while remote source discovery is failing.")
            }
            _ => Some("No articles are available in this workspace yet."),
        };
    }

    if search_active && source_active {
        Some("No articles match this source and search.")
    } else if search_active {
        Some("No articles match this search.")
    } else if source_active {
        Some("No articles match this source.")
    } else {
        Some("No articles are available in this workspace.")
    }
}

fn status_notice(state: &State, theme: ThemeTokens) -> Option<El> {
    let (category, message) = status_notice_label(state)?;
    let label = format!("{category} · {message}");
    let tone = match category {
        "Error" => NoticeTone::Error,
        "Partial" | "Stale" => NoticeTone::Warning,
        _ => NoticeTone::Info,
    };
    Some(kit_status_notice("status-notice", label, tone, theme))
}

fn toolbar(
    state: &State,
    filter_status: String,
    theme: ThemeTokens,
    stack_rows: bool,
) -> Option<El> {
    let retry_persistence_button = (state.persistence_state == PersistenceState::Unavailable
        && state.persistence_path.is_some())
    .then(|| {
        el().key("retry-persistence")
            .role("button")
            .label("Retry local storage")
            .focusable(true)
            .size(170.0, 36.0)
            .radius(9.0)
            .center()
            .fill(theme.bg)
            .on_press(|state: &mut State| {
                state.retry_persistence();
            })
            .child(text("Retry local storage").color(theme.text))
    });
    let history_query_input = (state.workspace == Workspace::History).then(|| {
        text_field(
            &state.history_query,
            tok::type_::BODY,
            "history-query",
            "History query (explicit opt-in)",
            "Search remote history",
            theme,
        )
        .w_full()
        .h(36.0)
        .on_edit(|state: &mut State| &mut state.history_query)
    });
    let remote_access_label = (state.workspace == Workspace::Feed)
        .then(|| text("Local feed · remote opt-in in sidebar").color(theme.text_secondary));
    let mut action_buttons = Vec::new();
    if let Some(retry_persistence_button) = retry_persistence_button {
        action_buttons.push(retry_persistence_button);
    }
    if matches!(state.workspace, Workspace::Feed | Workspace::Discover) {
        return (!action_buttons.is_empty())
            .then(|| row().w_full().gap(8.0).children(action_buttons));
    }
    let scope_row = {
        let label = text("Scope").color(theme.text_secondary);
        let workspace = pill(workspace_copy(state.workspace).0, true, theme);
        let source = pill(
            format!("Source · {}", state.selected_source_name()),
            false,
            theme,
        );
        let status = text(filter_status).color(theme.text_secondary);
        if stack_rows {
            col()
                .w_full()
                .gap(5.0)
                .child(row().w_full().gap(7.0).children([label, workspace, source]))
                .child(status)
        } else {
            row()
                .w_full()
                .gap(7.0)
                .children([label, workspace, source, status])
        }
    };
    let filter_row = {
        let label = text("Filters").color(theme.text_secondary);
        let hint = text("Use the search field above to filter titles or sources")
            .color(theme.text_secondary);
        if stack_rows {
            col().w_full().gap(4.0).children([label, hint])
        } else {
            row().w_full().gap(7.0).children([label, hint])
        }
    };
    Some(
        col()
            .key("feed-toolbar")
            .w_full()
            .padding(4.0)
            .gap(4.0)
            .radius(0.0)
            .border(0.0, theme.separator)
            .fill(theme.bg)
            .child(scope_row)
            .child(filter_row)
            .children(remote_access_label)
            .children(history_query_input)
            .child(row().gap(8.0).children(action_buttons)),
    )
}

fn feed_panel(
    state: &State,
    visible_items: Arc<Vec<FeedItem>>,
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
) -> El {
    let compact_width = geometry.layout.compact_width;
    let stack_toolbar_rows = toolbar_stacks(geometry.layout, geometry.feed_width);
    let visible_count = visible_items.len();
    let selected_id = state.selected_item.clone();
    let item_keys = Arc::clone(&visible_items);
    let item_rows = Arc::clone(&visible_items);
    let scroll_items = Arc::clone(&visible_items);
    let feed_scope = format!(
        "{:?}|{}|{}",
        state.workspace, state.selected_source, state.filter_text.text
    );
    let feed_rows = col()
        .key("feed-rows")
        .w_full()
        .growth(GrowthSpec::default())
        .virtual_rows(
            visible_count,
            FEED_ROW_HEIGHT as f32,
            move |_: &State, index| format!("item-{}", item_keys[index].id).into(),
            move |state: &State, index| {
                feed_item_row(&item_rows[index], selected_id.as_deref(), state, theme)
            },
        );
    let empty_state = (visible_items.is_empty())
        .then(|| empty_state_label(state))
        .flatten()
        .map(|empty_label| {
            col()
                .key("empty-state")
                .w_full()
                .padding(24.0)
                .center()
                .child(
                    text(empty_label)
                        .w_full()
                        .color(theme.text_secondary)
                        .wrap_anywhere(),
                )
        });
    let status = filter_status(state, visible_count);
    let mut panel = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .child(hero_panel(state, visible_count, theme, stack_toolbar_rows))
        .children(status_notice(state, theme))
        .children(toolbar(state, status, theme, stack_toolbar_rows))
        .child(
            col()
                .key("feed-items")
                .w_full()
                .grow(1.0)
                // Keep nested compact scrolling measurable.
                .min_h(if compact_width { 220.0 } else { 0.0 })
                .gap(5.0)
                .scroll(ScrollSpec::default())
                .on_scroll_offset_state::<State>(move |state, pos, _tx| {
                    state.record_feed_scroll_for_items(
                        scroll_items.as_slice(),
                        f64::from(pos.offset[1]),
                        f64::from(pos.viewport[1]),
                        &feed_scope,
                    );
                })
                .children(empty_state)
                .child(feed_rows),
        );
    if compact_width {
        panel = panel.min_h(geometry.feed_min_height);
    } else {
        panel = panel.h_full();
    }
    panel
}

fn right_rail(
    state: &State,
    visible_items: &Arc<Vec<FeedItem>>,
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
) -> El {
    let compact_width = geometry.layout.compact_width;
    let selected_item = state
        .selected_item
        .as_deref()
        .and_then(|id| visible_items.iter().find(|item| item.id == id));
    let mut rail = col()
        .key("detail-inspector")
        .w(geometry.detail_width)
        .shrink()
        .min_w(200.0)
        .gap(0.0)
        .child(detail_panel(selected_item, state, theme))
        .children(
            (state.workspace == Workspace::History).then(|| history_event_panel(state, theme)),
        )
        .child(reading_summary(visible_items, state, theme))
        .child(summary_panel(visible_items, theme));
    if compact_width {
        // Give compact inspector cards a measurable outer scroll height.
        let min_height = if state.workspace == Workspace::History {
            geometry.history_rail_min_height
        } else {
            geometry.rail_min_height
        };
        rail = rail.w_full().min_w(0.0).min_h(min_height);
    } else {
        rail = rail.h_full();
    }
    rail
}

fn topbar(state: &State, theme: ThemeTokens, compact_width: bool) -> El {
    let (title, _, description) = workspace_copy(state.workspace);
    let title_block = col()
        .gap(2.0)
        .child(text(title).font(tok::type_::TITLE).color(theme.text))
        .child(text(description).color(theme.text_secondary));
    let theme_toggle = icon_button(
        "theme-toggle",
        if state.appearance.is_dark() {
            "☀"
        } else {
            "☾"
        },
        state.appearance.toggle_label(),
        theme,
        ControlSemantics::interactive(),
    )
    .on_press(|state: &mut State| state.toggle_appearance());
    let mut bar = row().w_full().gap(10.0).center_y();
    if !matches!(state.workspace, Workspace::Feed | Workspace::Discover) {
        bar = bar.child(title_block);
    }
    if !compact_width && !matches!(state.workspace, Workspace::Feed | Workspace::Discover) {
        bar = bar.child(
            col()
                .grow(1.0)
                .center()
                .child(text("Siftivra / LatestNews reference").color(theme.text_secondary)),
        );
    }
    bar.child(theme_toggle)
}

fn workspace_layout(
    state: &State,
    visible_items: &Arc<Vec<FeedItem>>,
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
) -> El {
    let compact_width = geometry.layout.compact_width;
    let feed = feed_panel(state, Arc::clone(visible_items), theme, geometry);
    let feed = if compact_width {
        feed
    } else {
        feed.w(geometry.feed_width).shrink()
    };
    let rail = right_rail(state, visible_items, theme, geometry);
    if compact_width {
        col()
            .key("workspace-content")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(WORKSPACE_GAP)
            .scroll(ScrollSpec::default())
            .child(feed)
            .child(rail)
    } else {
        row()
            .key("workspace-content")
            .w_full()
            .grow(1.0)
            .gap(WORKSPACE_GAP)
            .child(feed)
            .child(rail)
    }
}

fn window_chrome(theme: ThemeTokens) -> El {
    row()
        .key("window-chrome")
        .role("banner")
        .w_full()
        .h(64.0)
        .px(12.0)
        .center_y()
        .justify_center()
        .fill(theme.chrome)
        .child(text("Siftivra").color(theme.text_secondary))
}

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = ThemeTokens::for_mode(state.appearance);
    let geometry = responsive_geometry(cx.window_width(), cx.window_height());
    let visible_items = visible_items_for_view(state);
    let main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(MAIN_PADDING)
        .gap(14.0)
        .fill(theme.bg)
        .child(topbar(state, theme, geometry.layout.compact_width))
        .child(workspace_layout(state, &visible_items, theme, geometry));
    let body = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        // Compact heights scroll the sidebar; compact widths stack the rail.
        .child(sidebar(
            state,
            theme,
            geometry.layout.compact_height,
            geometry.sidebar_width,
        ))
        .child(main);
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(window_chrome(theme))
        .child(body)
}
#[cfg(test)]
#[path = "ui_layout_tests.rs"]
mod tests;
