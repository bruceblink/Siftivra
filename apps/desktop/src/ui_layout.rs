use std::sync::Arc;
use rune::tok;
use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, row, text};
use siftivra_core::feed::FeedItem;
use crate::COMPACT_BREAKPOINT;
use crate::crawler_catalog::status_label;
use crate::design_system::ThemeTokens;
use crate::feed::{ALL_SOURCES, DEFAULT_REMOTE_BASE_URL, FeedStatus};
use crate::reading_ui::feed_item_row;
use crate::state::{FEED_ROW_HEIGHT, PersistenceState, State, Workspace};
use crate::ui_kit::{
    ControlSemantics, NoticeTone, icon_button, status_notice as kit_status_notice, text_field,
};
use super::filtered_items_for_state;
#[path = "ui_components.rs"]
mod ui_components;
#[path = "ui_detail_components.rs"]
mod ui_detail_components;
use ui_components::{
    brand, hero_panel, history_event_panel, pill, reading_summary, source_button, summary_panel,
    workspace_copy, workspace_nav_button,
};
use ui_detail_components::detail_panel;
const SIDEBAR_WIDTH: f32 = 236.0;
const DETAIL_RAIL_MIN_WIDTH: f32 = 520.0;
pub(crate) const MIN_FEED_WIDTH: f32 = 320.0;
const MAIN_PADDING: f32 = 0.0;
const WORKSPACE_GAP: f32 = 0.0;
const WIDE_FEED_RATIO: f32 = 0.42;
const WIDE_FEED_MAX_WIDTH: f32 = 720.0;
const COMPACT_FEED_MIN_HEIGHT: f32 = 760.0;
const COMPACT_RAIL_MIN_HEIGHT: f32 = 520.0;
const COMPACT_HISTORY_RAIL_MIN_HEIGHT: f32 = 660.0;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ResponsiveLayout {
    pub(crate) compact_width: bool,
    pub(crate) compact_height: bool,
}
pub(crate) fn responsive_layout(width: f32, height: f32) -> ResponsiveLayout {
    ResponsiveLayout {
        compact_width: width < COMPACT_BREAKPOINT.0,
        compact_height: height < COMPACT_BREAKPOINT.1,
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ResponsiveGeometry {
    pub(crate) layout: ResponsiveLayout,
    pub(crate) feed_width: f32,
    pub(crate) detail_width: f32,
    pub(crate) feed_min_height: f32,
    pub(crate) rail_min_height: f32,
    pub(crate) history_rail_min_height: f32,
}
pub(crate) fn responsive_geometry(width: f32, height: f32) -> ResponsiveGeometry {
    let layout = responsive_layout(width, height);
    let inner_width = (width - SIDEBAR_WIDTH - 2.0 * MAIN_PADDING).max(0.0);
    let (feed_width, detail_width) = if layout.compact_width {
        (inner_width.max(MIN_FEED_WIDTH), DETAIL_RAIL_MIN_WIDTH)
    } else {
        let feed = (inner_width * WIDE_FEED_RATIO)
            .clamp(MIN_FEED_WIDTH, WIDE_FEED_MAX_WIDTH)
            .min((inner_width - DETAIL_RAIL_MIN_WIDTH).max(MIN_FEED_WIDTH));
        let detail = (inner_width - feed - WORKSPACE_GAP).max(DETAIL_RAIL_MIN_WIDTH);
        (feed, detail)
    };
    ResponsiveGeometry {
        layout,
        feed_width,
        detail_width,
        feed_min_height: if layout.compact_width {
            COMPACT_FEED_MIN_HEIGHT
        } else {
            0.0
        },
        rail_min_height: if layout.compact_width {
            COMPACT_RAIL_MIN_HEIGHT
        } else {
            0.0
        },
        history_rail_min_height: if layout.compact_width {
            COMPACT_HISTORY_RAIL_MIN_HEIGHT
        } else {
            0.0
        },
    }
}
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
fn remote_context(state: &State, theme: ThemeTokens) -> El {
    let catalog_status = status_label(state.crawler_catalog);
    col()
        .key("remote-status")
        .role("status")
        .label(format!(
            "LatestNews remote access explicit opt-in · {catalog_status}"
        ))
        .w_full()
        .padding(14.0)
        .gap(4.0)
        .radius(14.0)
        .border(1.0, theme.separator)
        .fill(theme.bg)
        .child(text("LatestNews").color(theme.text))
        .child(
            text("Remote access is explicit opt-in.")
                .color(theme.text_secondary)
                .wrap_anywhere(),
        )
}
fn status_notice_label(status: &FeedStatus) -> Option<(&'static str, String)> {
    let category = match status {
        FeedStatus::RemoteLoading
        | FeedStatus::RemoteSourcesLoading
        | FeedStatus::HistoryLoading
        | FeedStatus::HistoryEventLoading => "Loading",
        FeedStatus::RemoteError(_)
        | FeedStatus::RemoteSourcesError(_)
        | FeedStatus::HistoryError(_)
        | FeedStatus::HistoryEventError(_) => "Error",
        FeedStatus::RemoteDegraded(_) => "Partial",
        FeedStatus::Stale => "Stale",
        _ => return None,
    };
    Some((category, status.label()))
}
fn status_notice(state: &State, theme: ThemeTokens) -> Option<El> {
    let (category, message) = status_notice_label(&state.status)?;
    let label = format!("{category} · {message}");
    let tone = match category {
        "Error" => NoticeTone::Error,
        "Partial" | "Stale" => NoticeTone::Warning,
        _ => NoticeTone::Info,
    };
    Some(kit_status_notice("status-notice", label, tone, theme))
}

fn remote_opt_in_controls(state: &State, theme: ThemeTokens) -> El {
    let remote_base_input = text_field(
        &state.remote_base_url,
        tok::type_::BODY,
        "remote-base-url",
        "Remote base URL (explicit opt-in)",
        DEFAULT_REMOTE_BASE_URL,
        theme,
    )
    .w_full()
    .h(34.0)
    .on_edit(|state: &mut State| &mut state.remote_base_url);
    let remote_discover_button = el()
        .key("remote-discover")
        .role("button")
        .label("Discover remote sources (explicit opt-in)")
        .focusable(true)
        .h(34.0)
        .w_full()
        .radius(7.0)
        .center()
        .fill(theme.bg)
        .on_press(|state: &mut State| state.begin_source_discovery())
        .child(text("Discover sources").color(theme.text));
    let remote_connect_button = el()
        .key("remote-refresh")
        .role("button")
        .label("Connect to real service (explicit opt-in)")
        .focusable(true)
        .h(34.0)
        .w_full()
        .radius(7.0)
        .center()
        .fill(theme.bg)
        .on_press(|state: &mut State| state.begin_remote_refresh())
        .child(text("Connect service").color(theme.text));
    col()
        .key("remote-opt-in-controls")
        .w_full()
        .gap(5.0)
        .child(text("REMOTE OPT-IN").color(theme.text_secondary))
        .child(remote_base_input)
        .child(remote_discover_button)
        .child(remote_connect_button)
}

fn sidebar(state: &State, theme: ThemeTokens, compact_height: bool) -> El {
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label(if state.selected_source == ALL_SOURCES {
                "Select all sources (selected)"
            } else {
                "Select all sources"
            })
            .focusable(true)
            .focus_selected(false)
            .h(34.0)
            .w_full()
            .px(10.0)
            .center_y()
            .radius(7.0)
            .fill(if state.selected_source == ALL_SOURCES {
                theme.selected
            } else {
                theme.card
            })
            .on_press(|state: &mut State| state.selected_source = ALL_SOURCES.to_owned())
            .child(text("All sources").color(theme.text)),
    )
    .chain(
        state
            .source_options
            .iter()
            .map(|source| source_button(source, state, theme)),
    );
    let feed_nav = workspace_nav_button("◈", "Feed", state.workspace == Workspace::Feed, theme)
        .on_press(|state: &mut State| state.set_workspace(Workspace::Feed));
    let history_nav = workspace_nav_button(
        "⌕",
        "History archive",
        state.workspace == Workspace::History,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::History));
    let reading_nav = workspace_nav_button(
        "▣",
        "Reading list",
        state.workspace == Workspace::ReadingList,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::ReadingList));
    let hidden_nav =
        workspace_nav_button("×", "Hidden", state.workspace == Workspace::Hidden, theme)
            .on_press(|state: &mut State| state.set_workspace(Workspace::Hidden));
    let mut source_list = col()
        .key("source-list")
        .w_full()
            .min_h(if compact_height { 110.0 } else { 0.0 })
            .gap(4.0)
        .scroll(ScrollSpec::default())
        .children(source_buttons);
    if !compact_height {
        source_list = source_list.grow(1.0);
    }
    let mut sidebar = col()
        .key("workspace-sidebar")
        .w(SIDEBAR_WIDTH)
        .shrink()
        .min_w(SIDEBAR_WIDTH)
        .h_full()
        .padding(14.0)
        .gap(8.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        // The headless `--chrome` overlay occupies the native title-bar band.
        // Keep the product sidebar below that band so traffic lights never
        // cover the brand or the first navigation control.
        .child(el().key("window-chrome-inset").w_full().h(46.0).fill(theme.card))
        .child(brand(theme))
        .child(
            text_field(
                &state.filter_text,
                tok::type_::BODY,
                "global-search",
                "Search title or source",
                "Search",
                theme,
            )
            .w_full()
            .h(34.0)
            .on_edit(|state: &mut State| &mut state.filter_text),
        )
        .child(text("WORKSPACE").color(theme.text_secondary))
        .child(feed_nav)
        .child(history_nav)
        .child(reading_nav)
        .child(hidden_nav)
        .child(text("SOURCES").color(theme.text_secondary))
        .child(source_list)
        .child(remote_context(state, theme))
        .child(remote_opt_in_controls(state, theme))
        .child(text("Settings").color(theme.text_secondary));
    if compact_height {
        sidebar = sidebar.scroll(ScrollSpec::default());
    }
    sidebar
}

fn toolbar(state: &State, filter_status: String, theme: ThemeTokens, compact_width: bool) -> El {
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
    let scope_row = {
        let label = text("Scope").color(theme.text_secondary);
        let workspace = pill(workspace_copy(state.workspace).0, true, theme);
        let source = pill(
            format!("Source · {}", state.selected_source_name()),
            false,
            theme,
        );
        let status = text(filter_status).color(theme.text_secondary);
        if compact_width {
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
        if compact_width {
            col().w_full().gap(4.0).children([label, hint])
        } else {
            row().w_full().gap(7.0).children([label, hint])
        }
    };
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
        .child(row().gap(8.0).children(action_buttons))
}

fn feed_panel(
    state: &State,
    visible_items: Arc<Vec<FeedItem>>,
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
) -> El {
    let compact_width = geometry.layout.compact_width;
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
    let empty_label = match state.workspace {
        Workspace::History => {
            "No history results yet. Enter a query and search the selected service."
        }
        Workspace::ReadingList => "No saved items yet. Use Save on a Feed row to build this list.",
        Workspace::Hidden => "No hidden items. Hidden rows can be restored from this workspace.",
        Workspace::Feed => "No items match this source and title filter.",
    };
    let empty_state = (visible_items.is_empty()).then(|| {
        col()
            .key("empty-state")
            .w_full()
            .padding(24.0)
            .center()
            .child(text(empty_label).color(theme.text_secondary))
    });
    let status = filter_status(state, visible_count);
    let mut panel = col()
        .grow(1.0)
        .shrink()
        .min_w(0.0)
        .gap(6.0)
        .child(hero_panel(state, visible_count, theme, compact_width))
        .children(status_notice(state, theme))
        .child(toolbar(state, status, theme, compact_width))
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
    let mut bar = row().w_full().gap(10.0).center_y().child(title_block);
    if !compact_width {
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
        .child(workspace_layout(
            state,
            &visible_items,
            theme,
            geometry,
        ));
    row()
        .w_full()
        .h_full()
        // Compact heights scroll the sidebar; compact widths stack the rail.
        .child(sidebar(state, theme, geometry.layout.compact_height))
        .child(main)
}
#[cfg(test)]
#[path = "ui_layout_tests.rs"]
mod tests;
