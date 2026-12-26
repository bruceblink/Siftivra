use rune::{Env, Key, KeyEvent, Runtime, TextEdit};

use crate::state::{State, UtilityPanel, Workspace};
use crate::ui::{on_key, view};

fn has_key(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.key.as_deref() == Some(key))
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
