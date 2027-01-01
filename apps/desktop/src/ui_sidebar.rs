use super::ui_components::{source_button, workspace_nav_button};
use crate::design_system::{Appearance, ThemeTokens};
use crate::feed::ALL_SOURCES;
use crate::state::{State, UtilityPanel, Workspace};
use crate::ui_kit::{icons, text_field};
use rune::tok::TextStyle;
use rune::{El, ScrollSpec, col, el, icon, row, text};

use super::ui_geometry::WORKSPACE_HEADER_HEIGHT;

#[path = "ui_quit_guard.rs"]
mod ui_quit_guard;

const SIDEBAR_SEARCH_STYLE: TextStyle = TextStyle::new(15.0, 400.0);
const SIDEBAR_LABEL_STYLE: TextStyle = TextStyle::new(12.0, 600.0);
const SIDEBAR_BODY_STYLE: TextStyle = TextStyle::new(13.0, 400.0);
const SIDEBAR_SMALL_STYLE: TextStyle = TextStyle::new(12.0, 400.0);

pub(super) fn pending_quit_notice(state: &State, theme: ThemeTokens) -> Option<El> {
    ui_quit_guard::pending_quit_notice(state, theme)
}

fn navigation_focus(element: El, theme: ThemeTokens) -> El {
    if theme.dark {
        element
    } else {
        element.focus_ring(2.0, 2.0, theme.focus)
    }
}

fn theme_toggle(state: &State, theme: ThemeTokens) -> El {
    let label = state.appearance.toggle_label();
    el().key("theme-toggle")
        .role("button")
        .label(label)
        .help(label)
        .focusable(true)
        .press_on_return()
        .tab_always(true)
        .size(36.0, 36.0)
        .radius(theme.radius.control)
        .border(1.0, theme.control_border)
        .fill(theme.surface)
        .hover_fill(theme.hover)
        .hover_border(theme.focus)
        .press_fill(theme.selected)
        .focus_ring(2.0, 2.0, theme.focus)
        .center()
        .child(
            icon(
                if state.appearance == Appearance::Dark {
                    &icons::SUN
                } else {
                    &icons::MOON
                },
                18.0,
            )
            .color(theme.text),
        )
        .on_press(|state: &mut State| state.toggle_appearance())
}

fn brand_row(state: &State, theme: ThemeTokens, sidebar_width: f32) -> El {
    let brand_size = (sidebar_width * 0.08 + 6.0).clamp(18.0, 24.0);
    row()
        .key("sidebar-brand-row")
        .w_full()
        .h(WORKSPACE_HEADER_HEIGHT)
        .gap(6.0)
        .center_y()
        .justify_between()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.separator)
        .child(
            row()
                .key("sidebar-brand")
                .gap(6.0)
                .center_y()
                .shrink()
                .min_w(0.0)
                .child(
                    icon(&icons::SIFTIVRA_BRAND, 26.0)
                        .key("sidebar-brand-mark")
                        .a11y_hidden(),
                )
                .child(
                    text("Siftivra")
                        .font(TextStyle::new(brand_size, 650.0))
                        .color(theme.text)
                        .shrink()
                        .min_w(0.0)
                        .truncate(),
                ),
        )
        .child(theme_toggle(state, theme))
}

fn search_field(state: &State, theme: ThemeTokens) -> El {
    row()
        .key("global-search-surface")
        .w_full()
        .h(38.0)
        .gap(7.0)
        .px(9.0)
        .center_y()
        .radius(theme.radius.control)
        .border(1.0, theme.control_border)
        .fill(theme.surface)
        .hover_border(theme.focus)
        .focus_visible_within_ring(1.0, 0.0, theme.focus)
        .child(
            icon(&icons::SEARCH, 15.0)
                .color(theme.text_secondary)
                .a11y_hidden(),
        )
        .child(
            text_field(
                &state.filter_text,
                SIDEBAR_SEARCH_STYLE,
                "global-search",
                "Search title or source",
                "Search",
                theme,
            )
            .h(34.0)
            .py(8.0)
            .grow(1.0)
            .shrink()
            .min_w(0.0)
            .color(theme.text)
            .on_edit(|state: &mut State| &mut state.filter_text)
            .on_input_change(|state: &mut State, _| {
                state.close_utility_panel();
                state.clear_feed_new_items();
                state.restore_feed_scroll_after_items_change();
            }),
        )
}

pub(super) fn remote_action_button(
    key: &'static str,
    label: &'static str,
    title: &'static str,
    glyph: &'static rune::Icon,
    show_glyph: bool,
    theme: ThemeTokens,
    on_press: impl Fn(&mut State) + 'static,
) -> El {
    let mut button = row()
        .key(key)
        .role("button")
        .label(title)
        .help(title)
        .focusable(true)
        .w_full()
        .h(32.0)
        .px(8.0)
        .gap(if show_glyph { 7.0 } else { 0.0 })
        .center_y()
        .radius(theme.radius.control)
        .border(1.0, theme.necessary_control_border)
        .fill(theme.surface)
        .hover_fill(theme.hover)
        .hover_border(theme.focus)
        .focus_ring(2.0, 2.0, theme.focus)
        .on_press(on_press);
    if show_glyph {
        button = button.child(icon(glyph, 15.0).color(theme.text_secondary).a11y_hidden());
    }
    button.child(
        text(label)
            .font(if show_glyph {
                SIDEBAR_BODY_STYLE
            } else {
                SIDEBAR_SMALL_STYLE
            })
            .color(theme.text)
            .shrink()
            .min_w(0.0)
            .truncate(),
    )
}

fn all_sources_button(state: &State, theme: ThemeTokens) -> El {
    let selected = state.selected_source == ALL_SOURCES;
    row()
        .key("source-all")
        .role("button")
        .label(if selected {
            "Select all sources (selected)"
        } else {
            "Select all sources"
        })
        .focusable(true)
        .focus_selected(selected)
        .a11y_selected(selected)
        .h(34.0)
        .w_full()
        .px(10.0)
        .gap(8.0)
        .center_y()
        .radius(theme.radius.control)
        .fill(if selected { theme.selected } else { theme.card })
        .hover_fill(theme.hover)
        .on_press(|state: &mut State| {
            state.close_utility_panel();
            state.select_source(ALL_SOURCES);
        })
        .child(
            icon(&icons::NEWSPAPER, 15.0)
                .color(if selected && !theme.dark {
                    theme.focus
                } else {
                    theme.text_secondary
                })
                .a11y_hidden(),
        )
        .child(
            text("All sources")
                .font(if selected && !theme.dark {
                    TextStyle::new(13.0, 600.0)
                } else {
                    SIDEBAR_BODY_STYLE
                })
                .color(theme.text)
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
}

fn workspace_section(state: &State, theme: ThemeTokens) -> El {
    let feed_nav = workspace_nav_button(
        &icons::NEWSPAPER,
        "Feed",
        state.utility_panel.is_none() && !state.briefing_open && state.workspace == Workspace::Feed,
        theme,
    )
    .on_press(|state: &mut State| {
        state.close_utility_panel();
        state.set_workspace(Workspace::Feed);
    });
    let briefing_nav = workspace_nav_button(
        &icons::BOOK_OPEN,
        "Daily briefing",
        state.utility_panel.is_none() && state.briefing_open,
        theme,
    )
    .press_on_return()
    .tab_always(true)
    .on_press(|state: &mut State, tx: &mut rune::Tx| {
        state.open_briefing();
        tx.focus("briefing-overview", true);
    });
    let discover_nav = workspace_nav_button(
        &icons::COMPASS,
        "Discover",
        state.utility_panel.is_none()
            && !state.briefing_open
            && state.workspace == Workspace::Discover,
        theme,
    )
    .on_press(|state: &mut State| {
        state.close_utility_panel();
        state.discover_fixture();
    });
    let history_nav = workspace_nav_button(
        &icons::HISTORY,
        "History archive",
        state.utility_panel.is_none()
            && !state.briefing_open
            && state.workspace == Workspace::History,
        theme,
    )
    .on_press(|state: &mut State| {
        state.close_utility_panel();
        state.set_workspace(Workspace::History);
    });
    let reading_nav = workspace_nav_button(
        &icons::BOOKMARK,
        "Reading list",
        state.utility_panel.is_none()
            && !state.briefing_open
            && state.workspace == Workspace::ReadingList,
        theme,
    )
    .on_press(|state: &mut State| {
        state.close_utility_panel();
        state.set_workspace(Workspace::ReadingList);
    });
    let later_nav = workspace_nav_button(
        &icons::LATER,
        "Read later",
        state.utility_panel.is_none()
            && !state.briefing_open
            && state.workspace == Workspace::Later,
        theme,
    )
    .on_press(|state: &mut State| {
        state.close_utility_panel();
        state.set_workspace(Workspace::Later);
    });
    let hidden_nav = workspace_nav_button(
        &icons::EYE_OFF,
        "Hidden",
        state.utility_panel.is_none()
            && !state.briefing_open
            && state.workspace == Workspace::Hidden,
        theme,
    )
    .on_press(|state: &mut State| {
        state.close_utility_panel();
        state.set_workspace(Workspace::Hidden);
    });
    col()
        .key("workspace-navigation")
        .w_full()
        .gap(3.0)
        .child(
            text("WORKSPACE")
                .font(SIDEBAR_LABEL_STYLE)
                .color(theme.text_secondary),
        )
        .children(
            [
                feed_nav,
                briefing_nav,
                discover_nav,
                history_nav,
                reading_nav,
                later_nav,
                hidden_nav,
            ]
            .into_iter()
            .map(|navigation| navigation_focus(navigation, theme)),
        )
}

fn sources_section(state: &State, theme: ThemeTokens) -> El {
    let source_buttons = std::iter::once(navigation_focus(all_sources_button(state, theme), theme))
        .chain(
            state
                .source_options
                .iter()
                .map(|source| navigation_focus(source_button(source, state, theme), theme)),
        );
    let source_list = col()
        .key("source-list")
        .w_full()
        .gap(3.0)
        .children(source_buttons);
    col()
        .key("sidebar-sources")
        .w_full()
        .gap(3.0)
        .child(
            text("SOURCES")
                .font(SIDEBAR_LABEL_STYLE)
                .color(theme.text_secondary),
        )
        .child(source_list)
}

fn sidebar_contents(state: &State, theme: ThemeTokens, compact_height: bool) -> El {
    col()
        .key("sidebar-content")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(if compact_height { 8.0 } else { 10.0 })
        .scroll(ScrollSpec::default())
        .child(workspace_section(state, theme))
        .child(sources_section(state, theme))
}

fn utility_button(state: &State, theme: ThemeTokens, panel: UtilityPanel) -> El {
    let (key, label, glyph, back) = match panel {
        UtilityPanel::Settings => (
            "settings-open",
            "Settings",
            &icons::SETTINGS,
            "settings-back",
        ),
        UtilityPanel::Account => ("account-open", "Account", &icons::ACCOUNT, "account-back"),
    };
    let active = state.utility_panel == Some(panel);
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .press_on_return()
        .tab_always(true)
        .a11y_selected(active)
        .w_full()
        .h(38.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(theme.radius.control)
        .fill(if active { theme.selected } else { theme.card })
        .hover_fill(theme.hover)
        .focus_ring(2.0, 2.0, theme.focus)
        .child(icon(glyph, 17.0).color(theme.text_secondary).a11y_hidden())
        .child(text(label).font(SIDEBAR_BODY_STYLE).color(theme.text))
        .on_press(move |state: &mut State, tx: &mut rune::Tx| {
            state.open_utility_panel(panel);
            tx.focus(back, true);
        })
}

fn sidebar_footer(state: &State, theme: ThemeTokens) -> El {
    col()
        .key("sidebar-footer")
        .w_full()
        .gap(3.0)
        .pt(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.separator)
        .child(utility_button(state, theme, UtilityPanel::Account))
        .child(utility_button(state, theme, UtilityPanel::Settings))
}

pub(super) fn sidebar(
    state: &State,
    theme: ThemeTokens,
    compact_height: bool,
    sidebar_width: f32,
) -> El {
    let mut sidebar = col()
        .key("workspace-sidebar")
        .w(sidebar_width)
        .shrink()
        .min_w(sidebar_width)
        .h_full()
        .min_h(0.0)
        .px(12.0)
        .pb(12.0)
        .gap(if compact_height { 7.0 } else { 9.0 })
        .fill(if theme.dark {
            theme.card
        } else {
            theme.sidebar
        });
    sidebar = if theme.dark {
        sidebar.border(1.0, theme.card_border)
    } else {
        sidebar.border_sides([0.0, 1.0, 0.0, 0.0], theme.separator)
    };
    sidebar
        .child(brand_row(state, theme, sidebar_width))
        .child(search_field(state, theme))
        .children(ui_quit_guard::pending_quit_notice(state, theme))
        .child(sidebar_contents(state, theme, compact_height))
        .child(sidebar_footer(state, theme))
}

#[cfg(test)]
#[path = "ui_sidebar_remote_tests.rs"]
mod remote_tests;

#[cfg(test)]
mod tests {
    use super::{Appearance, State, sidebar};
    use crate::design_system::ThemeTokens;
    use rune::{Cx, Env, Key, KeyEvent, Mods, Runtime};

    fn focused_key(runtime: &Runtime<State>) -> Option<String> {
        runtime
            .elements()
            .into_iter()
            .find(|element| element.focused)
            .and_then(|element| element.key)
    }

    #[test]
    fn brand_mark_and_title_fit_before_the_theme_control() {
        fn view(state: &State, _: &mut Cx<State>) -> rune::El {
            sidebar(state, ThemeTokens::for_mode(state.appearance), false, 150.0)
        }

        for appearance in [Appearance::Light, Appearance::Dark] {
            let state = State {
                appearance,
                ..State::default()
            };
            let mut runtime = Runtime::new(state, view, (150.0, 640.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = runtime.elements();
            let mark = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("sidebar-brand-mark"))
                .unwrap();
            let titles: Vec<_> = elements
                .iter()
                .filter(|element| element.text.as_deref() == Some("Siftivra"))
                .collect();
            let toggle = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("theme-toggle"))
                .unwrap();
            assert_eq!(titles.len(), 1);
            let title = titles[0];
            assert!(!mark.focusable);
            assert!(mark.rect[0] + mark.rect[2] <= title.rect[0]);
            assert!(title.rect[0] + title.rect[2] <= toggle.rect[0]);
            assert!(toggle.rect[0] + toggle.rect[2] <= 150.0);
            assert!(
                (mark.rect[1] + mark.rect[3] / 2.0 - toggle.rect[1] - toggle.rect[3] / 2.0).abs()
                    < 2.0
            );
        }
    }

    #[test]
    fn restricted_tab_order_reaches_theme_toggle_then_search() {
        fn view(state: &State, _: &mut Cx<State>) -> rune::El {
            sidebar(state, ThemeTokens::for_mode(state.appearance), false, 200.0)
        }

        let initial_appearance = Appearance::Light;
        let state = State {
            appearance: initial_appearance,
            ..State::default()
        };
        let mut runtime = Runtime::new(state, view, (200.0, 640.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        runtime.set_full_keyboard_access(false);

        runtime.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        assert_eq!(focused_key(&runtime).as_deref(), Some("theme-toggle"));

        runtime.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        assert_eq!(runtime.state.appearance, Appearance::Dark);

        runtime.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        assert_eq!(focused_key(&runtime).as_deref(), Some("global-search"));
    }

    #[test]
    fn light_workspace_navigation_is_reachable_by_keyboard() {
        fn view(state: &State, _: &mut Cx<State>) -> rune::El {
            sidebar(state, ThemeTokens::for_mode(state.appearance), false, 200.0)
        }

        let state = State {
            appearance: Appearance::Light,
            ..State::default()
        };
        let mut runtime = Runtime::new(state, view, (200.0, 640.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        runtime.set_full_keyboard_access(true);

        for expected in ["theme-toggle", "global-search", "workspace-feed"] {
            runtime.key(KeyEvent {
                key: Key::Tab,
                mods: Mods::default(),
            });
            runtime.frame(0.0);
            assert_eq!(focused_key(&runtime).as_deref(), Some(expected));
        }

        assert!(runtime.elements().into_iter().any(|element| {
            element.key.as_deref() == Some("workspace-feed")
                && element.focus_visible
                && element.focused
        }));
    }
}
