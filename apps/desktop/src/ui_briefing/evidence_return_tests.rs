use crate::state::State;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const CARD: &str = "briefing-card-trend-4-41-1";
const POINT: &str = "series-1-point-1";
const DETAIL_SCROLL: &str = "briefing-detail-scroll";

fn frame(runtime: &mut Runtime<State>) {
    for _ in 0..8 {
        runtime.frame(1.0 / 60.0);
    }
}

fn runtime(width: f32) -> Runtime<State> {
    let mut state = State::default();
    state.open_briefing();
    state.briefing_select_event(4);
    if width < 840.0 {
        state.briefing_enter_detail(CARD.into());
    }
    let mut runtime = Runtime::new(state, crate::ui::view, (width, 480.0), Env::new(true, 1.0));
    runtime.on_key = Some(crate::ui::on_key);
    frame(&mut runtime);
    runtime
}

fn reveal(runtime: &mut Runtime<State>, key: &str) {
    runtime.update(|_, tx| tx.scroll_into_view_in(DETAIL_SCROLL, key));
    frame(runtime);
}

fn focused(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && e.focused && !e.exiting)
}

fn escape(runtime: &mut Runtime<State>) {
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    frame(runtime);
}

fn round_trip(width: f32, opener: &str, button: bool) {
    let mut runtime = runtime(width);
    reveal(&mut runtime, opener);
    let offset = runtime.scroll_offset_f64(DETAIL_SCROLL).unwrap().1;
    assert!(
        offset > 0.0,
        "the event must be scrolled before opening evidence"
    );
    runtime.try_click(opener).expect("visible evidence control");
    frame(&mut runtime);
    assert!(runtime.state.briefing.selected_evidence().is_some());
    assert!(focused(&runtime, "briefing-evidence-title"));
    assert_eq!(runtime.scroll_offset_f64(DETAIL_SCROLL).unwrap().1, 0.0);
    if button {
        let back = if width < 840.0 {
            "briefing-compact-back"
        } else {
            "briefing-evidence-back"
        };
        runtime.try_click(back).expect("visible back button");
        frame(&mut runtime);
    } else {
        escape(&mut runtime);
    }
    assert!(runtime.state.briefing.selected_evidence().is_none());
    assert!(focused(&runtime, opener), "focus should return to {opener}");
    let restored = runtime.scroll_offset_f64(DETAIL_SCROLL).unwrap().1;
    assert!(
        (restored - offset).abs() < 2.0,
        "scroll {offset} became {restored}"
    );
    if width < 840.0 {
        escape(&mut runtime);
        assert!(focused(&runtime, CARD), "list focus should remain intact");
    }
}

#[test]
fn evidence_returns_to_current_update_in_both_layouts() {
    for width in [720.0, 1100.0] {
        for button in [false, true] {
            round_trip(width, "current-evidence-0", button);
        }
    }
}

#[test]
fn evidence_returns_to_chart_point_in_both_layouts() {
    for width in [720.0, 1100.0] {
        for button in [false, true] {
            round_trip(width, POINT, button);
        }
    }
}

#[test]
fn missing_or_stale_opener_returns_to_the_event_title() {
    for stale in [false, true] {
        let mut runtime = runtime(1100.0);
        reveal(&mut runtime, POINT);
        let citation = runtime
            .state
            .briefing
            .selected_detail()
            .unwrap()
            .card
            .update
            .evidence[0]
            .citation
            .clone();
        runtime.update(|state, _| {
            state.briefing_show_evidence_from(
                citation,
                if stale { POINT } else { "missing" }.into(),
            );
            if stale {
                // Simulate a selection changing while the evidence is open.
                state.briefing.selected_event = Some(2);
            }
        });
        frame(&mut runtime);
        escape(&mut runtime);
        assert!(focused(&runtime, "briefing-event-title"));
        assert_eq!(runtime.scroll_offset_f64(DETAIL_SCROLL).unwrap().1, 0.0);
    }
}

#[test]
fn resizing_evidence_keeps_the_opener_visible_on_return() {
    let mut runtime = runtime(1100.0);
    reveal(&mut runtime, POINT);
    runtime.try_click(POINT).unwrap();
    frame(&mut runtime);
    runtime.set_viewport((480.0, 420.0), 1.0);
    frame(&mut runtime);
    escape(&mut runtime);
    assert!(focused(&runtime, POINT));
    runtime.try_click(POINT).expect("restored point is visible");
}

#[test]
fn historical_update_returns_to_the_visible_card_after_resizing() {
    let mut runtime = runtime(1100.0);
    runtime.update(|state, _| {
        state.briefing_select_event(1);
        let old = state
            .briefing
            .selected_detail()
            .unwrap()
            .timeline
            .iter()
            .find(|u| u.key.version == 1)
            .unwrap()
            .key;
        state.briefing_select_update(old);
    });
    frame(&mut runtime);
    reveal(&mut runtime, "current-evidence-0");
    runtime.try_click("current-evidence-0").unwrap();
    frame(&mut runtime);
    runtime.set_viewport((720.0, 480.0), 1.0);
    frame(&mut runtime);
    escape(&mut runtime);
    escape(&mut runtime);
    assert!(focused(&runtime, "briefing-card-correction-1-11-2"));
}
