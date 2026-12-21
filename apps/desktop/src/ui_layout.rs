use std::sync::Arc;

use rune::tok;
use rune::{Cx, El, GrowthSpec, ScrollSpec, col, el, row, text, text_input};
use siftivra_core::feed::FeedItem;

use crate::COMPACT_BREAKPOINT;
use crate::feed::{ALL_SOURCES, DEFAULT_REMOTE_BASE_URL};
use crate::reading_ui::feed_item_row;
use crate::state::{FEED_ROW_HEIGHT, State, Workspace};

use super::filtered_items_for_state;

#[path = "ui_components.rs"]
mod ui_components;

use ui_components::{
    brand, detail_panel, hero_panel, pill, reading_summary, source_button, summary_panel,
    persistence_control, workspace_copy, workspace_nav_button,
};

const TITLEBAR_SAFE_INSET: f32 = 44.0;

/// Layout decisions derived from the native window dimensions.
///
/// The compact breakpoint is independent from the native minimum so a real
/// window can enter the responsive layout before it reaches the resize floor.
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

fn visible_items_for_view(state: &State) -> Arc<Vec<FeedItem>> {
    Arc::new(
        filtered_items_for_state(state)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>(),
    )
}

fn filter_status(state: &State, visible_count: usize) -> String {
    let reading_persistence_status = state
        .reading_persistence_error
        .as_deref()
        .map(|error| format!(" · {error}"))
        .unwrap_or_default();
    let history_persistence_status = state
        .history_persistence_error
        .as_deref()
        .map(|error| format!(" · {error}"))
        .unwrap_or_default();
    format!(
        "Showing {visible_count} · source: {} · saved: {}{reading_persistence_status}{history_persistence_status}",
        state.selected_source_name(),
        state.saved_count(),
    )
}

fn sidebar(state: &State, theme: tok::Theme, compact_height: bool) -> El {
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label("Select all sources")
            .focusable(true)
            .focus_selected(state.selected_source == ALL_SOURCES)
            .h(34.0)
            .w_full()
            .px(10.0)
            .center_y()
            .radius(9.0)
            .fill(if state.selected_source == ALL_SOURCES {
                tok::accent(0, true)
            } else {
                theme.bg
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
    let hidden_nav = workspace_nav_button("×", "Hidden", state.workspace == Workspace::Hidden, theme)
        .on_press(|state: &mut State| state.set_workspace(Workspace::Hidden));
    let mut sidebar = col()
        .key("workspace-sidebar")
        .w(220.0)
        .shrink()
        .min_w(220.0)
        .h_full()
        .padding(14.0)
        .gap(9.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(brand(theme))
        .child(text("WORKSPACE").color(theme.text_secondary))
        .child(feed_nav)
        .child(history_nav)
        .child(reading_nav)
        .child(hidden_nav)
        .child(text("SOURCES").color(theme.text_secondary))
        .child(
            col()
                .key("source-list")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(4.0)
                .scroll(ScrollSpec::default())
                .children(source_buttons),
        )
        .child(
            col()
                .key("remote-status")
                .w_full()
                .padding(9.0)
                .gap(2.0)
                .radius(9.0)
                .fill(theme.bg)
                .child(text("LatestNews").color(theme.text))
                .child(text("Remote opt-in only.").color(theme.text_secondary)),
        );
    if let Some(control) = persistence_control(state, theme) {
        sidebar = sidebar.child(control);
    }
    if compact_height {
        sidebar = sidebar.scroll(ScrollSpec::default());
    }
    sidebar
}

fn toolbar(
    state: &State,
    filter_status: String,
    theme: tok::Theme,
    compact_width: bool,
) -> El {
    let discover_button = el()
        .key("remote-discover")
        .role("button")
        .label("Discover remote sources (explicit opt-in)")
        .focusable(true)
        .size(170.0, 36.0)
        .radius(9.0)
        .center()
        .fill(theme.bg)
        .on_press(|state: &mut State| state.begin_source_discovery())
        .child(text("Discover sources").color(theme.text));
    let remote_button = el()
        .key("remote-refresh")
        .role("button")
        .label("Connect to real service (explicit opt-in)")
        .focusable(true)
        .size(170.0, 36.0)
        .radius(9.0)
        .center()
        .fill(theme.bg)
        .on_press(|state: &mut State| state.begin_remote_refresh())
        .child(text("Connect service").color(theme.text));
    let history_query_input = (state.workspace == Workspace::History).then(|| {
        text_input(&state.history_query, tok::type_::BODY)
            .key("history-query")
            .label("History query (explicit opt-in)")
            .placeholder("Search remote history", theme.text_secondary)
            .single_line()
            .w_full()
            .h(36.0)
            .on_edit(|state: &mut State| &mut state.history_query)
    });
    let action_buttons = if state.workspace == Workspace::History {
        vec![]
    } else {
        vec![discover_button, remote_button]
    };
    let scope_row = {
        let label = text("Scope").color(theme.text_secondary);
        let workspace = pill(workspace_copy(state.workspace).0, true, theme);
        let source = pill(format!("Source · {}", state.selected_source_name()), false, theme);
        let status = text(filter_status).color(theme.text_secondary);
        if compact_width {
            col()
                .w_full()
                .gap(5.0)
                .children([label, workspace, source, status])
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
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(scope_row)
        .child(filter_row)
        .child(
            text_input(&state.remote_base_url, tok::type_::BODY)
                .key("remote-base-url")
                .label("Remote base URL (explicit opt-in)")
                .placeholder(DEFAULT_REMOTE_BASE_URL, theme.text_secondary)
                .single_line()
                .w_full()
                .h(36.0)
                .on_edit(|state: &mut State| &mut state.remote_base_url),
        )
        .children(history_query_input)
        .child(row().gap(8.0).children(action_buttons))
}

fn feed_panel(
    state: &State,
    visible_items: Arc<Vec<FeedItem>>,
    theme: tok::Theme,
    compact_width: bool,
) -> El {
    let visible_count = visible_items.len();
    let selected_id = state.selected_item.clone();
    let item_keys = Arc::clone(&visible_items);
    let item_rows = Arc::clone(&visible_items);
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
        .gap(10.0)
        .child(hero_panel(state, visible_count, theme))
        .child(toolbar(state, status, theme, compact_width))
        .child(
            col()
                .key("feed-items")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .scroll(ScrollSpec::default())
                .on_scroll_offset_state::<State>(move |state, pos, _tx| {
                    state.record_feed_scroll(
                        visible_count,
                        f64::from(pos.offset[1]),
                        f64::from(pos.viewport[1]),
                        &feed_scope,
                    );
                })
                .children(empty_state)
                .child(feed_rows),
        );
    if compact_width {
        panel = panel.min_h(620.0);
    } else {
        panel = panel.h_full();
    }
    panel
}

fn right_rail(
    state: &State,
    visible_items: &Arc<Vec<FeedItem>>,
    theme: tok::Theme,
    compact_width: bool,
) -> El {
    let selected_item = state
        .selected_item
        .as_deref()
        .and_then(|id| visible_items.iter().find(|item| item.id == id));
    let mut rail = col()
        .w(250.0)
        .shrink()
        .min_w(200.0)
        .gap(10.0)
        .child(detail_panel(selected_item, state, theme))
        .child(reading_summary(visible_items, state, theme))
        .child(summary_panel(visible_items, theme));
    if compact_width {
        rail = rail.w_full().min_w(0.0).min_h(0.0);
    } else {
        rail = rail.h_full();
    }
    rail
}

fn topbar(state: &State, theme: tok::Theme, compact_width: bool) -> El {
    let mut bar = row()
        .w_full()
        .gap(10.0)
        .center_y()
        .child(
            text_input(&state.filter_text, tok::type_::BODY)
                .key("global-search")
                .label("Search title or source")
                .placeholder("Search title or source", theme.text_secondary)
                .single_line()
                .w(if compact_width { 320.0 } else { 420.0 })
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.filter_text),
        );
    if !compact_width {
        bar = bar.child(text("Siftivra / LatestNews reference").color(theme.text_secondary));
    }
    bar
}

fn workspace_layout(
    state: &State,
    visible_items: &Arc<Vec<FeedItem>>,
    theme: tok::Theme,
    compact_width: bool,
) -> El {
    let feed = feed_panel(state, Arc::clone(visible_items), theme, compact_width);
    let rail = right_rail(state, visible_items, theme, compact_width);
    if compact_width {
        col()
            .key("workspace-content")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .gap(12.0)
            .scroll(ScrollSpec::default())
            .child(feed)
            .child(rail)
    } else {
        row()
            .key("workspace-content")
            .w_full()
            .grow(1.0)
            .gap(12.0)
            .child(feed)
            .child(rail)
    }
}

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let layout = responsive_layout(cx.window_width(), cx.window_height());
    let visible_items = visible_items_for_view(state);
    let main = col()
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .padding(14.0)
        .gap(12.0)
        .fill(theme.bg)
        .child(topbar(state, theme, layout.compact_width))
        .child(workspace_layout(
            state,
            &visible_items,
            theme,
            layout.compact_width,
        ));
    row()
        .w_full()
        .h_full()
        // Keep app content below native traffic lights. Compact heights scroll
        // the sidebar, while compact widths stack the detail rail below Feed.
        .pt(TITLEBAR_SAFE_INSET)
        .child(sidebar(state, theme, layout.compact_height))
        .child(main)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use siftivra_storage::StorageKey;

    use super::{ResponsiveLayout, responsive_layout};
    use crate::{COMPACT_BREAKPOINT, WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};
    use crate::key_provider::{KeyProviderError, StorageKeyProvider};
    use crate::state::{PersistenceState, State};

    struct UiProvider;

    impl StorageKeyProvider for UiProvider {
        fn get_or_create(
            &self,
            _profile: &str,
            _account_scope: &str,
        ) -> Result<StorageKey, KeyProviderError> {
            Err(KeyProviderError::SecureStore)
        }

        fn clear_cached_key(&self) {}
    }

    #[test]
    fn responsive_thresholds_match_the_compact_breakpoint() {
        assert_eq!(
            responsive_layout(COMPACT_BREAKPOINT.0, COMPACT_BREAKPOINT.1),
            ResponsiveLayout {
                compact_width: false,
                compact_height: false,
            }
        );
        assert_eq!(
            responsive_layout(COMPACT_BREAKPOINT.0 - 1.0, COMPACT_BREAKPOINT.1),
            ResponsiveLayout {
                compact_width: true,
                compact_height: false,
            }
        );
        assert_eq!(
            responsive_layout(COMPACT_BREAKPOINT.0, COMPACT_BREAKPOINT.1 - 1.0),
            ResponsiveLayout {
                compact_width: false,
                compact_height: true,
            }
        );
    }

    #[test]
    fn native_minimum_is_inside_the_compact_layout() {
        assert_eq!(
            responsive_layout(WINDOW_MIN_SIZE.0, WINDOW_MIN_SIZE.1),
            ResponsiveLayout {
                compact_width: true,
                compact_height: true,
            }
        );
    }

    #[test]
    fn initial_window_uses_the_full_workbench_layout() {
        assert_eq!(
            responsive_layout(WINDOW_INITIAL_SIZE.0, WINDOW_INITIAL_SIZE.1),
            ResponsiveLayout {
                compact_width: false,
                compact_height: false,
            }
        );
    }

    #[test]
    fn persistence_control_is_hidden_for_session_only_and_has_state_copy() {
        let session_only = State::default();
        assert!(super::ui_components::persistence_control_copy(&session_only).is_none());
        assert!(super::ui_components::persistence_control(
            &session_only,
            rune::tok::theme(true)
        )
        .is_none());

        let mut state = State {
            persistence_provider: Some(Arc::new(UiProvider)),
            ..State::default()
        };
        assert!(super::ui_components::persistence_control_copy(&state).is_none());
        state.persistence_state = PersistenceState::Unlocked;
        assert_eq!(
            super::ui_components::persistence_control_copy(&state),
            Some(("Lock local storage", true))
        );
        assert!(super::ui_components::persistence_control(&state, rune::tok::theme(true)).is_some());
        state.persistence_state = PersistenceState::Locked;
        assert_eq!(
            super::ui_components::persistence_control_copy(&state),
            Some(("Unlock local storage", true))
        );
        assert!(super::ui_components::persistence_control(&state, rune::tok::theme(true)).is_some());
        state.persistence_state = PersistenceState::Unavailable;
        assert_eq!(
            super::ui_components::persistence_control_copy(&state),
            Some(("Unlock local storage", true))
        );
        state.persistence_state = PersistenceState::Unlocking;
        assert_eq!(
            super::ui_components::persistence_control_copy(&state),
            Some(("Unlocking local storage…", false))
        );
        assert!(super::ui_components::persistence_control(&state, rune::tok::theme(true)).is_some());
    }

    #[test]
    fn persistence_control_action_locks_unlocked_state_and_ignores_unlocking() {
        let mut state = State {
            persistence_provider: Some(Arc::new(UiProvider)),
            persistence_state: PersistenceState::Unlocked,
            ..State::default()
        };
        super::ui_components::activate_persistence_control(&mut state);
        assert_eq!(state.persistence_state, PersistenceState::Locked);

        state.persistence_state = PersistenceState::Unlocking;
        super::ui_components::activate_persistence_control(&mut state);
        assert_eq!(state.persistence_state, PersistenceState::Unlocking);
    }
}
