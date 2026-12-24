use super::filtered_items_for_state;
use crate::design_system::ThemeTokens;
use crate::feed::FeedStatus;
use crate::state::{State, Workspace};
use crate::ui_kit::{NoticeTone, status_notice as kit_status_notice};
use rune::tok;
use rune::{Cx, El, ScrollSpec, col, el, row, text};
use siftivra_core::feed::FeedItem;
use std::sync::Arc;
#[path = "ui_components.rs"]
mod ui_components;
#[path = "ui_detail_components.rs"]
mod ui_detail_components;
#[path = "ui_discover_mock.rs"]
mod ui_discover_mock;
#[path = "ui_feed_column.rs"]
mod ui_feed_column;
#[path = "ui_feed_new_items.rs"]
mod ui_feed_new_items;
#[path = "ui_feed_scroll.rs"]
mod ui_feed_scroll;
#[path = "ui_feed_time.rs"]
mod ui_feed_time;
#[path = "ui_feed_type.rs"]
mod ui_feed_type;
#[path = "ui_filter_status.rs"]
mod ui_filter_status;
#[path = "ui_geometry.rs"]
mod ui_geometry;
#[path = "ui_history_event_panel.rs"]
mod ui_history_event_panel;
#[path = "ui_history_filters.rs"]
mod ui_history_filters;
#[path = "ui_persistence_controls.rs"]
mod ui_persistence_controls;
#[path = "ui_sidebar.rs"]
mod ui_sidebar;
#[path = "ui_source_diagnostics.rs"]
mod ui_source_diagnostics;
use ui_components::{hero_panel, reading_summary, summary_panel};
use ui_detail_components::{detail_content, detail_header, detail_panel};
use ui_feed_scroll::{feed_hero, feed_rows};
use ui_filter_status::filter_status;
use ui_geometry::{
    DETAIL_CONTENT_INSET, MAIN_PADDING, ResponsiveGeometry, WORKSPACE_DIVIDER_WIDTH, WORKSPACE_GAP,
    responsive_geometry, toolbar_stacks,
};
use ui_history_event_panel::history_event_panel;
use ui_persistence_controls::retry_persistence_button;
use ui_sidebar::sidebar;
const INITIAL_FEED_EMPTY_STATE: &str =
    "No articles yet. Refresh to load sample articles or connect to a service.";
fn visible_items_for_view(state: &State) -> Arc<Vec<FeedItem>> {
    Arc::new(
        filtered_items_for_state(state)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}
fn inspector_content_inset(key: &'static str, content: El) -> El {
    col()
        .key(key)
        .w_full()
        .min_w(0.0)
        .px(DETAIL_CONTENT_INSET)
        .child(content)
}
fn status_notice_label(state: &State) -> Option<(&'static str, String)> {
    let category = match &state.status {
        FeedStatus::RemoteLoading
        | FeedStatus::CrawlerLoading
        | FeedStatus::RemoteSourcesLoading => "Loading",
        FeedStatus::HistoryLoading | FeedStatus::HistoryEventLoading => "Loading",
        FeedStatus::Error(_) | FeedStatus::CrawlerError(_) => "Error",
        FeedStatus::RemoteError(_)
        | FeedStatus::RemoteBatchError { .. }
        | FeedStatus::RemoteSourcesError(_)
        | FeedStatus::HistoryError(_)
        | FeedStatus::HistoryEventError(_) => "Error",
        FeedStatus::RemoteDegraded(_) | FeedStatus::HistoryPartial { .. } => "Partial",
        FeedStatus::Stale => "Stale",
        FeedStatus::RemoteSourcesPendingConnection | FeedStatus::CrawlerNotDue => "Info",
        FeedStatus::HistoryRefreshed | FeedStatus::HistoryEventRefreshed
            if state.history_result_notice().is_some() =>
        {
            "Info"
        }
        _ => return None,
    };
    let message = match &state.status {
        FeedStatus::RemoteDegraded(degraded) => degraded.notice_label(!state.feed_items.is_empty()),
        FeedStatus::RemoteBatchError { failure, .. } => {
            let retained = if state.feed_items.is_empty() {
                "no previous Feed was available"
            } else {
                "previous Feed retained"
            };
            format!("{} · {retained}", failure.summary())
        }
        _ => status_message(state),
    };
    Some((category, message))
}

fn status_message(state: &State) -> String {
    let status = match &state.status {
        FeedStatus::RemoteDegraded(degraded) => {
            degraded.label_with_previous_feed_retained(!state.feed_items.is_empty())
        }
        status => status.label(),
    };
    match state.history_result_notice() {
        Some(notice) if matches!(state.status, FeedStatus::HistoryRefreshed) => notice.to_owned(),
        Some(notice) => format!("{status} · {notice}"),
        None => status,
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
                FeedStatus::RemoteLoading
                | FeedStatus::CrawlerLoading
                | FeedStatus::RemoteSourcesLoading,
            ) => None,
            (Workspace::History, FeedStatus::HistoryError(_)) => {
                Some("The history request failed before any articles were available.")
            }
            (Workspace::History, FeedStatus::HistoryRefreshed) => Some(
                if state.history_results_request.is_some()
                    && state.history_result_notice().is_some()
                {
                    "The previous history search returned no articles."
                } else {
                    "No articles matched the history query."
                },
            ),
            (Workspace::History, _) => {
                Some("No history results yet. Enter a query and search the selected service.")
            }
            (Workspace::Feed | Workspace::Discover, FeedStatus::Idle) => {
                Some(INITIAL_FEED_EMPTY_STATE)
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
            (Workspace::Feed | Workspace::Discover, FeedStatus::RemoteNoSources) => Some(
                "No enabled sources are available for this service. Discover sources again after the service enables a source.",
            ),
            (
                Workspace::Feed | Workspace::Discover,
                FeedStatus::RemoteError(_) | FeedStatus::RemoteBatchError { .. },
            ) => Some("No earlier articles are available while the service request is failing."),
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

    if state.workspace == Workspace::Feed
        && state.feed_type_filter != crate::state::FeedTypeFilter::All
    {
        Some("No articles match this type and the current filters.")
    } else if state.workspace == Workspace::Feed
        && state.feed_column_filter != crate::state::FeedColumnFilter::All
    {
        Some("No articles match this column and the current source or search.")
    } else if search_active && source_active {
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
    let retry_persistence_button = retry_persistence_button(state, theme);
    let history_query_input = (state.workspace == Workspace::History)
        .then(|| ui_history_filters::fields(state, theme, stack_rows));
    let mut action_buttons = Vec::new();
    if let Some(retry_persistence_button) = retry_persistence_button {
        action_buttons.push(retry_persistence_button);
    }
    if state.workspace == Workspace::Feed {
        return Some(
            col()
                .w_full()
                .gap(6.0)
                .child(ui_feed_time::toolbar(
                    state,
                    theme,
                    stack_rows,
                    action_buttons,
                ))
                .child(ui_feed_column::toolbar(state, theme, stack_rows)),
        );
    }
    if state.workspace == Workspace::Discover {
        return Some(
            row()
                .w_full()
                .h(40.0)
                .center_y()
                .gap(8.0)
                .child(ui_discover_mock::action(state, theme))
                .children(action_buttons),
        );
    }
    let status = text(filter_status)
        .w_full()
        .min_w(0.0)
        .color(theme.text_secondary)
        .wrap_anywhere();
    Some(
        col()
            .key("feed-toolbar")
            .w_full()
            .padding(6.0)
            .gap(6.0)
            .radius(0.0)
            .border(0.0, theme.separator)
            .fill(theme.bg)
            .child(status)
            .children(history_query_input)
            .child(row().gap(8.0).children(action_buttons)),
    )
}

fn empty_state_panel(state: &State, theme: ThemeTokens) -> Option<El> {
    let empty_label = empty_state_label(state)?;
    let (title, hint) = if empty_label == INITIAL_FEED_EMPTY_STATE {
        let (title, hint) = empty_label.split_once(". ").unwrap_or((empty_label, ""));
        (title, Some(hint))
    } else {
        (empty_label, None)
    };
    let mut copy = col()
        .w_full()
        .min_w(0.0)
        .padding(20.0)
        .gap(5.0)
        .center()
        .child(
            text(title)
                .font(tok::type_::TITLE)
                .color(theme.text)
                .wrap_anywhere(),
        );
    if let Some(hint) = hint {
        copy = copy.child(
            text(hint)
                .font(tok::type_::BODY)
                .color(theme.text_secondary)
                .wrap_anywhere(),
        );
    }
    let panel = row()
        .key("empty-state")
        .w_full()
        .grow(1.0)
        .min_h(160.0)
        .center()
        .child(copy);
    Some(if matches!(state.status, FeedStatus::RemoteNoSources) {
        panel.role("status").label(empty_label)
    } else {
        panel
    })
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
    let scroll_items = Arc::clone(&visible_items);
    let feed_scope = format!(
        "{:?}|{}|{}|{:?}|{:?}",
        state.workspace,
        state.selected_source,
        state.filter_text.text,
        state.feed_column_filter,
        state.feed_type_filter
    );
    let feed_rows = feed_rows(
        Arc::clone(&visible_items),
        state.selected_item.clone(),
        theme,
        state.feed_scroll_restore.is_some(),
    );
    let empty_state = visible_items
        .is_empty()
        .then(|| empty_state_panel(state, theme))
        .flatten();
    let status = filter_status(state, visible_count);
    let mut panel = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .child(feed_hero(state, visible_count, theme, stack_toolbar_rows))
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
    if state.workspace == Workspace::History {
        return history_rail(state, selected_item, visible_items, theme, geometry);
    }

    let mut rail = col()
        .key("detail-inspector")
        .w(geometry.detail_width)
        .min_w(200.0)
        .gap(10.0)
        .children(ui_source_diagnostics::panel(state, theme))
        .child(detail_panel(selected_item, state, theme))
        .child(inspector_summaries(state, visible_items, theme));
    if compact_width {
        rail = rail.w_full().min_w(0.0).min_h(geometry.rail_min_height);
    } else {
        rail = rail.shrink().h_full().scroll(ScrollSpec::default());
    }
    rail
}

fn history_rail(
    state: &State,
    selected_item: Option<&FeedItem>,
    visible_items: &[FeedItem],
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
) -> El {
    let selected = selected_item.map(|item| (item, state.reading_status(&item.id)));
    let header = detail_header(selected, state.reading_actions_enabled(), theme)
        .sticky_top(0.0)
        .fill(theme.bg);
    let article = detail_content(selected_item, state, theme, selected_item.is_none());
    let event = inspector_content_inset("history-event-inset", history_event_panel(state, theme));
    let summaries = inspector_summaries(state, visible_items, theme);

    if geometry.layout.compact_width {
        let detail = col()
            .key("article-detail")
            .w_full()
            .min_w(0.0)
            .min_h(geometry.history_rail_min_height)
            .gap(10.0)
            .child(header)
            .child(article)
            .child(event)
            .child(el().key("history-inspector-spacer").grow(1.0).min_h(0.0))
            .child(summaries);
        return col()
            .key("detail-inspector")
            .w_full()
            .min_w(0.0)
            .min_h(geometry.history_rail_min_height)
            .child(detail);
    }

    let body = col()
        .key("history-inspector-scroll")
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .shrink()
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(article)
        .child(event);
    let detail = col()
        .key("article-detail")
        .w_full()
        .min_w(0.0)
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .child(header)
        .child(body);
    col()
        .key("detail-inspector")
        .w(geometry.detail_width)
        .min_w(200.0)
        .h_full()
        .min_h(0.0)
        .gap(10.0)
        .child(detail)
        .child(summaries)
}

fn inspector_summaries(state: &State, items: &[FeedItem], theme: ThemeTokens) -> El {
    let summaries = row()
        .key("inspector-summaries")
        .w_full()
        .min_w(0.0)
        .gap(10.0)
        .children([
            reading_summary(items, state, theme),
            summary_panel(items, theme),
        ]);
    if state.workspace == Workspace::History || !theme.dark {
        inspector_content_inset("inspector-summaries-inset", summaries)
    } else {
        summaries
    }
}

fn workspace_layout(
    state: &State,
    visible_items: &Arc<Vec<FeedItem>>,
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
) -> El {
    let compact_width = geometry.layout.compact_width;
    let column_gap = (WORKSPACE_GAP - WORKSPACE_DIVIDER_WIDTH) / 2.0;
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
            .gap(column_gap)
            .scroll(ScrollSpec::default())
            .child(feed)
            .child(
                col()
                    .key("workspace-divider")
                    .w_full()
                    .h(WORKSPACE_DIVIDER_WIDTH)
                    .fill(theme.separator),
            )
            .child(rail)
    } else {
        row()
            .key("workspace-content")
            .w_full()
            .grow(1.0)
            .gap(column_gap)
            .child(feed)
            .child(
                col()
                    .key("workspace-divider")
                    .w(WORKSPACE_DIVIDER_WIDTH)
                    .h_full()
                    .fill(theme.separator),
            )
            .child(rail)
    }
}

fn window_chrome(theme: ThemeTokens) -> El {
    row()
        .key("window-chrome")
        .w_full()
        .h(36.0)
        .window_drag()
        .fill(theme.chrome)
}

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = ThemeTokens::for_mode(state.appearance);
    let geometry = responsive_geometry(cx.window_width(), cx.window_height());
    let visible_items = visible_items_for_view(state);
    let main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .px(MAIN_PADDING)
        .fill(theme.bg)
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
