use rune::{Env, Key, KeyEvent, Runtime, TextEdit};

use crate::state::{State, UtilityPanel, Workspace};
use crate::ui::{on_key, view};

fn has_key(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.key.as_deref() == Some(key))
}

fn has_text(runtime: &Runtime<State>, text: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(text))
}

fn bounds(runtime: &Runtime<State>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

#[test]
fn service_actions_share_a_row_only_when_the_panel_has_room() {
    fn settings(state: &State, cx: &mut rune::Cx<State>) -> rune::El {
        super::view(
            state,
            crate::design_system::ThemeTokens::for_mode(state.appearance),
            UtilityPanel::Settings,
            cx.window_width(),
        )
    }
    for (width, horizontal) in [(320.0, false), (600.0, true)] {
        let mut runtime = Runtime::new(
            State::default(),
            settings,
            (width, 900.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let discover = bounds(&runtime, "remote-discover");
        let connect = bounds(&runtime, "remote-refresh");
        if horizontal {
            assert!((discover[1] - connect[1]).abs() < 1.0);
            assert!((discover[2] - connect[2]).abs() < 1.0);
        } else {
            assert!(discover[1] + discover[3] <= connect[1] + 1.0);
        }
        assert!(connect[0] + connect[2] <= width + 1.0);
    }
}

#[test]
fn utility_headings_and_sections_share_a_padded_content_edge() {
    for size in [(960.0, 640.0), (1280.0, 800.0), (1920.0, 1080.0)] {
        let mut runtime = Runtime::new(State::default(), view, size, Env::new(true, 1.0));
        runtime.frame(0.0);
        for (entry, section, back) in [
            ("settings-open", "appearance-section", "settings-back"),
            ("account-open", "account-profile-section", "account-back"),
        ] {
            runtime.click(entry);
            runtime.frame(0.0);
            let header = bounds(&runtime, "utility-panel-header");
            let title = bounds(&runtime, "utility-panel-title");
            let grid = bounds(&runtime, "utility-content-grid");
            let section = bounds(&runtime, section);
            let back = bounds(&runtime, back);
            assert!(
                (title[0] - header[0] - crate::ui_kit::CONTENT_INSET).abs() < 1.0,
                "{size:?}"
            );
            assert!((title[0] - grid[0]).abs() < 1.0, "{size:?}");
            assert!((title[0] - section[0]).abs() < 1.0, "{size:?}");
            assert!(
                (back[0] + back[2] - grid[0] - grid[2]).abs() < 1.0,
                "{size:?}"
            );
        }
    }
}

#[test]
fn utility_panels_show_separate_headings_and_status_text() {
    let mut runtime = Runtime::new(State::default(), view, (1280.0, 800.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.click("settings-open");
    runtime.frame(0.0);
    for title in [
        "Settings",
        "Appearance",
        "Workspace theme",
        "Service",
        "LatestNews",
    ] {
        assert!(has_text(&runtime, title), "missing {title}");
    }

    runtime.click("account-open");
    runtime.frame(0.0);
    for text in [
        "Account",
        "Local profile",
        "Signed out",
        "Account service is not configured.",
        "Account services",
        "Sync",
        "Billing",
        "Unavailable",
    ] {
        assert!(has_text(&runtime, text), "missing {text}");
    }
}

#[test]
fn utility_panels_preserve_workspace_and_expose_only_their_controls() {
    let mut state = State::default();
    state.refresh_fixture();
    let selected = state.selected_item.clone();
    state.filter_text = TextEdit::new("rust");
    let mut runtime = Runtime::new(state, view, (1280.0, 800.0), Env::new(true, 1.0));
    runtime.on_key = Some(on_key);
    runtime.frame(0.0);
    assert!(has_key(&runtime, "settings-open"));
    assert!(has_key(&runtime, "account-open"));
    assert!(!has_key(&runtime, "remote-base-url"));

    runtime.click("settings-open");
    runtime.frame(0.0);
    assert_eq!(runtime.state.utility_panel, Some(UtilityPanel::Settings));
    for key in [
        "settings-panel",
        "settings-back",
        "remote-base-url",
        "remote-discover",
        "remote-refresh",
    ] {
        assert!(has_key(&runtime, key), "missing {key}");
    }
    assert!(runtime.state.remote_result.is_none());

    runtime.click("account-open");
    runtime.frame(0.0);
    assert_eq!(runtime.state.utility_panel, Some(UtilityPanel::Account));
    assert!(!has_key(&runtime, "remote-base-url"));
    for key in [
        "account-panel",
        "account-back",
        "account-sync",
        "account-billing",
    ] {
        assert!(has_key(&runtime, key), "missing {key}");
    }
    assert!(runtime.elements().iter().any(|element| {
        element.key.as_deref() == Some("account-sign-in") && element.disabled && !element.focusable
    }));
    runtime.click("account-back");
    runtime.frame(0.0);
    assert_eq!(runtime.state.utility_panel, None);
    assert_eq!(runtime.state.workspace, Workspace::Feed);
    assert_eq!(runtime.state.selected_item, selected);
    assert_eq!(runtime.state.filter_text.text, "rust");
    assert!(runtime.state.remote_result.is_none());
}

#[test]
fn escape_from_settings_keeps_workspace_state() {
    let mut state = State::default();
    state.refresh_fixture();
    state.filter_text = TextEdit::new("rust");
    let selected = state.selected_item.clone();
    let mut runtime = Runtime::new(state, view, (1280.0, 800.0), Env::new(true, 1.0));
    runtime.on_key = Some(on_key);
    runtime.frame(0.0);
    runtime.click("settings-open");
    runtime.frame(0.0);
    assert_eq!(runtime.state.utility_panel, Some(UtilityPanel::Settings));
    runtime.click("remote-base-url");
    runtime.frame(0.0);
    assert!(runtime.state.remote_base_url.focused);
    runtime.key(KeyEvent::from(Key::Enter));
    runtime.frame(0.0);
    assert!(runtime.state.remote_result.is_none());
    assert_eq!(runtime.state.selected_item, selected);
    runtime.key(KeyEvent::from(Key::Escape));
    runtime.frame(0.0);
    if runtime.state.utility_panel.is_some() {
        // The native text editor may consume the first Escape to leave editing.
        runtime.key(KeyEvent::from(Key::Escape));
        runtime.frame(0.0);
    }
    assert_eq!(runtime.state.utility_panel, None);
    assert!(!runtime.state.remote_base_url.focused);
    assert_eq!(runtime.state.selected_item, selected);
    assert_eq!(runtime.state.filter_text.text, "rust");
    assert!(
        runtime
            .elements()
            .iter()
            .any(|element| { element.key.as_deref() == Some("settings-open") && element.focused })
    );
}

#[test]
fn closing_utility_panel_restores_the_recorded_scroll_offset() {
    let mut state = State {
        feed_scroll_offset: 312.5,
        ..State::default()
    };
    state.open_utility_panel(UtilityPanel::Settings);
    state.open_utility_panel(UtilityPanel::Account);
    state.close_utility_panel();
    assert_eq!(state.feed_scroll_restore, Some(312.5));
    assert_eq!(state.feed_scroll_offset, 312.5);
}
