use crate::state::State;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

const CARD: &str = "briefing-card-trend-4-41-1";
const LIST: &str = "briefing-list-scroll";
const DETAIL: &str = "briefing-detail-scroll";
const OPENER: &str = "current-evidence-0";
const POINT: &str = "series-1-point-1";

fn frame(runtime: &mut Runtime<State>) {
    for _ in 0..8 {
        runtime.frame(1.0 / 60.0);
    }
}

fn runtime(width: f32) -> Runtime<State> {
    let mut state = State::default();
    state.open_briefing();
    let mut runtime = Runtime::new(state, crate::ui::view, (width, 640.0), Env::new(true, 1.0));
    runtime.on_key = Some(crate::ui::on_key);
    frame(&mut runtime);
    runtime
}

fn has(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn focused(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && e.focused && !e.exiting)
}

fn reveal(runtime: &mut Runtime<State>, scroll: &str, key: &str) {
    runtime.update(|_, tx| tx.scroll_into_view_in(scroll, key));
    frame(runtime);
}

fn escape(runtime: &mut Runtime<State>) {
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    frame(runtime);
}

fn resize(runtime: &mut Runtime<State>, width: f32) {
    runtime.set_viewport((width, 640.0), 1.0);
    frame(runtime);
}

#[test]
fn native_minimum_uses_compact_navigation_and_wide_windows_keep_split_view() {
    let mut runtime = runtime(960.0);
    assert!(runtime.state.briefing.compact_layout);
    assert!(has(&runtime, LIST));
    assert!(!has(&runtime, DETAIL));
    reveal(&mut runtime, LIST, CARD);
    let offset = runtime.scroll_offset_f64(LIST).unwrap().1;
    runtime.try_click(CARD).unwrap();
    frame(&mut runtime);
    assert!(has(&runtime, DETAIL) && !has(&runtime, LIST));
    assert!(!has(&runtime, "briefing-nav"));
    reveal(&mut runtime, DETAIL, OPENER);
    runtime.try_click(OPENER).unwrap();
    frame(&mut runtime);
    assert!(has(&runtime, "briefing-evidence-title"));
    escape(&mut runtime);
    assert!(focused(&runtime, OPENER));
    escape(&mut runtime);
    assert!(focused(&runtime, CARD));
    assert!((runtime.scroll_offset_f64(LIST).unwrap().1 - offset).abs() < 2.0);
    for width in [1100.0, 1280.0] {
        resize(&mut runtime, width);
        assert!(!runtime.state.briefing.compact_layout);
        assert!(has(&runtime, LIST) && has(&runtime, DETAIL) && has(&runtime, "briefing-nav"));
    }
}

#[test]
fn resizing_detail_and_evidence_preserves_navigation_and_focus() {
    let mut runtime = runtime(960.0);
    reveal(&mut runtime, LIST, CARD);
    runtime.try_click(CARD).unwrap();
    frame(&mut runtime);
    resize(&mut runtime, 1100.0);
    resize(&mut runtime, 960.0);
    assert!(has(&runtime, DETAIL) && !has(&runtime, LIST));
    reveal(&mut runtime, DETAIL, OPENER);
    runtime.try_click(OPENER).unwrap();
    frame(&mut runtime);
    resize(&mut runtime, 1280.0);
    assert!(has(&runtime, "briefing-evidence-title"));
    resize(&mut runtime, 960.0);
    assert!(has(&runtime, "briefing-evidence-title") && !has(&runtime, LIST));
    escape(&mut runtime);
    assert!(focused(&runtime, OPENER));
    escape(&mut runtime);
    assert!(focused(&runtime, CARD));
}

#[test]
fn resizing_preserves_list_and_detail_positions() {
    let mut runtime = runtime(960.0);
    reveal(&mut runtime, LIST, CARD);
    let list_offset = runtime.scroll_offset_f64(LIST).unwrap().1;
    assert!(list_offset > 0.0);
    resize(&mut runtime, 1100.0);
    assert!((runtime.scroll_offset_f64(LIST).unwrap().1 - list_offset).abs() < 2.0);
    resize(&mut runtime, 960.0);
    assert!((runtime.scroll_offset_f64(LIST).unwrap().1 - list_offset).abs() < 2.0);
    runtime.try_click(CARD).unwrap();
    frame(&mut runtime);
    reveal(&mut runtime, DETAIL, POINT);
    runtime.update(|_, tx| tx.focus(POINT, true));
    frame(&mut runtime);
    assert!(focused(&runtime, POINT));
    assert_eq!(
        runtime.state.briefing.resize_detail_focus.as_deref(),
        Some(POINT)
    );
    let detail_offset = runtime.scroll_offset_f64(DETAIL).unwrap().1;
    assert!(detail_offset > 0.0);
    resize(&mut runtime, 1100.0);
    assert!(focused(&runtime, POINT));
    assert!(runtime.scroll_offset_f64(DETAIL).unwrap().1 > 0.0);
    resize(&mut runtime, 960.0);
    assert!(focused(&runtime, POINT));
    assert!(runtime.scroll_offset_f64(DETAIL).unwrap().1 > 0.0);
    escape(&mut runtime);
    assert!(focused(&runtime, CARD));
    assert!((runtime.scroll_offset_f64(LIST).unwrap().1 - list_offset).abs() < 2.0);
    resize(&mut runtime, 1100.0);
    resize(&mut runtime, 960.0);
    assert!(has(&runtime, LIST) && !has(&runtime, DETAIL));
}
