use crate::briefing::BriefingMode;
use crate::design_system::Appearance;
use crate::state::State;
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime};

const BACK: &str = "briefing-history-back";
const FORWARD: &str = "briefing-history-forward";
const CARD: &str = "briefing-card-correction-1-11-2";
const EVIDENCE: &str = "current-evidence-0";

fn settle(runtime: &mut Runtime<State>) {
    for _ in 0..8 {
        runtime.frame(1.0 / 60.0);
    }
}

fn element(runtime: &Runtime<State>, key: &str) -> rune::ElementInfo {
    runtime
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn press(runtime: &mut Runtime<State>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

fn tab_to(runtime: &mut Runtime<State>, key: &str) {
    for _ in 0..160 {
        if element(runtime, key).focused {
            return;
        }
        press(runtime, Key::Tab);
    }
    panic!("Tab did not reach {key}");
}

fn reveal(runtime: &mut Runtime<State>, scroll: &str, key: &str) {
    runtime.update(|_, tx| tx.scroll_into_view_in(scroll, key));
    settle(runtime);
}

fn check_arrow(runtime: &Runtime<State>, key: &str, name: &str, enabled: bool) {
    let arrow = element(runtime, key);
    assert_eq!(arrow.role, "button");
    assert_eq!(arrow.accessible_name.as_deref(), Some(name));
    assert!(arrow.help.is_some());
    assert_eq!(arrow.disabled, !enabled);
    assert_eq!(arrow.focusable, enabled);
    assert!(arrow.rect[2] <= 36.0 && arrow.rect[3] <= 36.0);
}

fn check_title_alignment(runtime: &Runtime<State>) {
    let title = element(runtime, "briefing-page-title").rect;
    let brand = element(runtime, "briefing-brand-title").rect;
    let back = element(runtime, BACK).rect;
    let forward = element(runtime, FORWARD).rect;
    assert!((title[0] - brand[0]).abs() < 1.0);
    assert!(back[0] >= title[0] + title[2]);
    assert!(back[0] - title[0] - title[2] <= 16.0);
    assert!(forward[0] >= back[0] + back[2]);
    assert!(forward[0] + forward[2] <= brand[0] + brand[2]);
    assert!((back[1] + back[3] / 2.0 - forward[1] - forward[3] / 2.0).abs() < 1.0);
}

#[test]
fn history_controls_promote_and_restore_pages_by_keyboard() {
    for width in [960.0, 1280.0] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let mut state = State {
                appearance,
                ..State::default()
            };
            state.open_briefing();
            let mut runtime =
                Runtime::new(state, crate::ui::view, (width, 640.0), Env::new(true, 1.0));
            runtime.on_key = Some(crate::ui::on_key);
            settle(&mut runtime);
            check_title_alignment(&runtime);
            check_arrow(&runtime, BACK, "Back", false);
            check_arrow(&runtime, FORWARD, "Forward", false);

            reveal(&mut runtime, "briefing-list-scroll", CARD);
            tab_to(&mut runtime, CARD);
            press(&mut runtime, Key::Enter);
            settle(&mut runtime);
            assert_eq!(runtime.state.briefing.selected_event, Some(1));
            check_arrow(&runtime, BACK, "Back", true);
            check_arrow(&runtime, FORWARD, "Forward", false);

            reveal(&mut runtime, "briefing-detail-scroll", EVIDENCE);
            tab_to(&mut runtime, EVIDENCE);
            press(&mut runtime, Key::Enter);
            settle(&mut runtime);
            assert!(runtime.state.briefing.selected_evidence().is_some());
            tab_to(&mut runtime, BACK);
            press(&mut runtime, Key::Enter);
            settle(&mut runtime);
            assert!(runtime.state.briefing.selected_evidence().is_none());
            assert!(element(&runtime, EVIDENCE).focused);
            check_arrow(&runtime, FORWARD, "Forward", true);
            tab_to(&mut runtime, FORWARD);
            press(&mut runtime, Key::Enter);
            settle(&mut runtime);
            assert!(runtime.state.briefing.selected_evidence().is_some());
            assert!(element(&runtime, "briefing-evidence-title").focused);
            press(&mut runtime, Key::Escape);
            settle(&mut runtime);
            assert!(runtime.state.briefing.selected_evidence().is_none());
            tab_to(&mut runtime, BACK);
            press(&mut runtime, Key::Enter);
            settle(&mut runtime);
            assert!(element(&runtime, CARD).focused);
            check_arrow(&runtime, BACK, "Back", false);
            check_arrow(&runtime, FORWARD, "Forward", true);
            tab_to(&mut runtime, FORWARD);
            press(&mut runtime, Key::Enter);
            settle(&mut runtime);
            assert_eq!(runtime.state.briefing.selected_event, Some(1));
            assert!(element(&runtime, "briefing-event-title").focused);
        }
    }
}

#[test]
fn forward_restores_the_evidence_scroll_position() {
    for width in [960.0, 1280.0] {
        let mut state = State::default();
        state.open_briefing();
        let mut runtime = Runtime::new(state, crate::ui::view, (width, 320.0), Env::new(true, 1.0));
        reveal(&mut runtime, "briefing-list-scroll", CARD);
        runtime.try_click(CARD).unwrap();
        settle(&mut runtime);
        reveal(&mut runtime, "briefing-detail-scroll", EVIDENCE);
        runtime.try_click(EVIDENCE).unwrap();
        settle(&mut runtime);
        runtime.update(|_, tx| tx.scroll_to_instant_f64("briefing-detail-scroll", 0.0, 100.0));
        settle(&mut runtime);
        let offset = runtime
            .scroll_offset_f64("briefing-detail-scroll")
            .unwrap()
            .1;
        assert!(offset > 0.0, "{width}: evidence must scroll before leaving");
        runtime.try_click(BACK).unwrap();
        settle(&mut runtime);
        runtime.try_click(FORWARD).unwrap();
        settle(&mut runtime);
        let restored = runtime
            .scroll_offset_f64("briefing-detail-scroll")
            .unwrap()
            .1;
        assert!(
            (restored - offset).abs() < 2.0,
            "{width}: {offset} became {restored}"
        );
    }
}

fn chord(runtime: &mut Runtime<State>, key: char, mods: Mods) {
    runtime.key(KeyEvent {
        key: Key::Command(key),
        mods,
    });
    settle(runtime);
}

#[test]
fn mac_history_chords_share_buttons_and_ignore_extra_modifiers() {
    let mut state = State::default();
    state.open_briefing();
    let mut runtime = Runtime::new(state, crate::ui::view, (1280.0, 640.0), Env::new(true, 1.0));
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.on_key = Some(crate::ui::on_key);
    settle(&mut runtime);
    runtime.update(|s, _| s.briefing_show_following());
    settle(&mut runtime);
    assert!(runtime.state.briefing_can_go_back());
    for mods in [
        Mods::NONE,
        Mods {
            shift: true,
            ..Mods::CMD
        },
        Mods {
            alt: true,
            ..Mods::CMD
        },
        Mods {
            ctrl: true,
            ..Mods::CMD
        },
    ] {
        chord(&mut runtime, '[', mods);
        assert!(runtime.state.briefing_can_go_back());
    }
    chord(&mut runtime, '[', Mods::CMD);
    assert!(!runtime.state.briefing_can_go_back());
    assert!(runtime.state.briefing_can_go_forward());
    assert_eq!(runtime.state.briefing.mode, BriefingMode::Overview);
    chord(&mut runtime, ']', Mods::CMD);
    assert!(runtime.state.briefing_can_go_back());
    assert!(!runtime.state.briefing_can_go_forward());
    assert_eq!(runtime.state.briefing.mode, BriefingMode::Following);

    runtime.set_key_platform(KeyPlatform::Linux);
    chord(&mut runtime, '[', Mods::CMD);
    assert_eq!(runtime.state.briefing.mode, BriefingMode::Following);
}

#[test]
fn history_chords_leave_topic_editing_and_confirmation_alone() {
    let mut state = State::default();
    state.open_briefing();
    state.briefing_show_following();
    state.briefing.topic_rules_open = true;
    let mut runtime = Runtime::new(state, crate::ui::view, (1280.0, 640.0), Env::new(true, 1.0));
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.on_key = Some(crate::ui::on_key);
    settle(&mut runtime);
    assert!(runtime.state.briefing_can_go_back());
    runtime.update(|_, tx| tx.focus("briefing-topic-name", true));
    settle(&mut runtime);
    assert!(element(&runtime, "briefing-topic-name").focused);
    chord(&mut runtime, '[', Mods::CMD);
    assert!(runtime.state.briefing_can_go_back());
    runtime.update(|s, tx| {
        s.briefing.topic_reset_confirm = true;
        tx.focus("briefing-topic-toggle", true);
    });
    settle(&mut runtime);
    check_arrow(&runtime, BACK, "Back", false);
    chord(&mut runtime, '[', Mods::CMD);
    assert!(runtime.state.briefing_can_go_back());
}

#[test]
fn history_button_shows_its_hover_help() {
    let mut state = State::default();
    state.open_briefing();
    state.briefing_show_following();
    let mut runtime = Runtime::new(state, crate::ui::view, (1280.0, 640.0), Env::new(true, 1.0));
    settle(&mut runtime);
    let [x, y, w, h] = element(&runtime, BACK).rect;
    runtime.pointer_move(x + w / 2.0, y + h / 2.0);
    settle(&mut runtime);
    runtime.frame(runtime.help_delay + 0.05);
    assert!(
        runtime
            .help_tooltip()
            .is_some_and(|(text, _)| text.contains("Go back in briefing history"))
    );
}

#[test]
fn history_keeps_the_correction_and_visible_opener_across_window_sizes() {
    const CORRECTION: &str = "current-evidence-1";
    for appearance in [Appearance::Light, Appearance::Dark] {
        let mut state = State {
            appearance,
            ..State::default()
        };
        state.open_briefing();
        let mut runtime = Runtime::new(
            state,
            crate::ui::view,
            crate::WINDOW_INITIAL_SIZE,
            Env::new(true, 1.0),
        );
        settle(&mut runtime);
        for key in [CARD, CORRECTION] {
            runtime.try_click(key).unwrap();
            settle(&mut runtime);
        }
        let citation = runtime
            .state
            .briefing
            .selected_evidence()
            .unwrap()
            .citation
            .clone();
        assert_eq!(citation.version, 2);
        for viewport in [crate::WINDOW_MIN_SIZE, (1350.0, 840.0)] {
            runtime.set_viewport(viewport, 1.0);
            settle(&mut runtime);
            runtime.try_click(BACK).unwrap();
            settle(&mut runtime);
            assert!(runtime.state.briefing.selected_evidence().is_none());
            let opener = element(&runtime, CORRECTION);
            let [_, y, _, height] = opener.rect;
            let [_, top, _, visible] = element(&runtime, "briefing-detail-scroll").rect;
            assert!(opener.focused);
            assert!(
                y >= top && y + height <= top + visible,
                "clipped opener at {viewport:?}: {y} + {height} in {top} + {visible}"
            );
            runtime.try_click(FORWARD).unwrap();
            settle(&mut runtime);
            assert!(element(&runtime, "briefing-evidence-title").focused);
            assert_eq!(
                runtime.state.briefing.selected_evidence().unwrap().citation,
                citation
            );
        }
    }
}
