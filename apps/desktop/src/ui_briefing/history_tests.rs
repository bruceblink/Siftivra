use crate::design_system::Appearance;
use crate::state::State;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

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
