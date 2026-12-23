use super::ui_components::{brand, source_button, workspace_nav_button};
use crate::crawler_catalog::status_label;
use crate::design_system::ThemeTokens;
use crate::feed::{ALL_SOURCES, DEFAULT_REMOTE_BASE_URL};
use crate::state::{State, Workspace};
use crate::ui_kit::text_field;
use rune::tok::TextStyle;
use rune::{El, ScrollSpec, col, el, row, text};

const SIDEBAR_SEARCH_STYLE: TextStyle = TextStyle::new(16.0, 400.0);

fn remote_context(state: &State, theme: ThemeTokens) -> El {
    let catalog_status = status_label(state.crawler_catalog);
    let body = if !state.crawler_catalog.is_empty()
        && state
            .crawler_catalog
            .iter()
            .all(|source| source.status == "Approved" && source.scope == "synthetic-test-fixture")
    {
        catalog_status.clone()
    } else {
        "Remote access is explicit opt-in.".to_owned()
    };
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
        .child(text(body).color(theme.text_secondary).wrap_anywhere())
}

fn remote_opt_in_controls(state: &State, theme: ThemeTokens) -> El {
    let remote_base_input = text_field(
        &state.remote_base_url,
        SIDEBAR_SEARCH_STYLE,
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

pub(super) fn sidebar(
    state: &State,
    theme: ThemeTokens,
    compact_height: bool,
    sidebar_width: f32,
) -> El {
    let all_sources_selected = state.selected_source == ALL_SOURCES;
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label(if all_sources_selected {
                "Select all sources (selected)"
            } else {
                "Select all sources"
            })
            .focusable(true)
            .focus_selected(all_sources_selected)
            .a11y_selected(all_sources_selected)
            .h(34.0)
            .w_full()
            .px(10.0)
            .center_y()
            .radius(7.0)
            .fill(if all_sources_selected {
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
    let feed_nav = workspace_nav_button("□", "Feed", state.workspace == Workspace::Feed, theme)
        .on_press(|state: &mut State| state.set_workspace(Workspace::Feed));
    let discover_nav = workspace_nav_button(
        "□",
        "Discover",
        state.workspace == Workspace::Discover,
        theme,
    )
    .on_press(|state: &mut State| state.discover_fixture());
    let history_nav = workspace_nav_button(
        "□",
        "History archive",
        state.workspace == Workspace::History,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::History));
    let reading_nav = workspace_nav_button(
        "□",
        "Reading list",
        state.workspace == Workspace::ReadingList,
        theme,
    )
    .on_press(|state: &mut State| state.set_workspace(Workspace::ReadingList));
    let hidden_nav =
        workspace_nav_button("□", "Hidden", state.workspace == Workspace::Hidden, theme)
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
        .w(sidebar_width)
        .shrink()
        .min_w(sidebar_width)
        .h_full()
        .padding(14.0)
        .gap(8.0)
        .border(1.0, theme.separator)
        .fill(theme.card)
        .child(brand(theme))
        .child(
            text_field(
                &state.filter_text,
                SIDEBAR_SEARCH_STYLE,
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
        .child(discover_nav)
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
