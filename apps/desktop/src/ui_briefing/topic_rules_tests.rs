use crate::state::State;
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn frame(runtime: &mut Runtime<State>) {
    for _ in 0..4 {
        runtime.frame(1.0 / 60.0);
    }
}

fn has(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && !e.exiting)
}

fn press(runtime: &mut Runtime<State>, key: &str) {
    runtime.update(|_, tx| {
        tx.scroll_into_view_in("briefing-list-scroll", key);
        tx.focus(key, true);
    });
    frame(runtime);
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    frame(runtime);
}

fn paste(runtime: &mut Runtime<State>, key: &str, text: &str) {
    runtime.update(|_, tx| {
        tx.scroll_into_view_in("briefing-list-scroll", key);
        tx.focus(key, true);
    });
    frame(runtime);
    runtime.paste(text);
    frame(runtime);
}

#[test]
fn topic_rules_require_preview_and_can_be_managed_with_keyboard() {
    for width in [960.0, 1280.0] {
        let mut state = State::default();
        state.open_briefing();
        state.briefing_show_following();
        let overview = state.briefing.overview();
        let mut runtime = Runtime::new(state, crate::ui::view, (width, 640.0), Env::new(true, 1.0));
        runtime.on_key = Some(crate::ui::on_key);
        frame(&mut runtime);
        assert!(has(&runtime, "briefing-topic-toggle"));
        assert!(!has(&runtime, "briefing-topic-name"));
        press(&mut runtime, "briefing-topic-toggle");
        assert!(has(&runtime, "briefing-topic-name"));
        assert!(!has(&runtime, "briefing-topic-save"));
        paste(&mut runtime, "briefing-topic-name", "Employment updates");
        paste(&mut runtime, "briefing-topic-term", "Employment");
        assert_eq!(
            runtime.state.briefing.topic_draft.name.text,
            "Employment updates"
        );
        assert_eq!(runtime.state.briefing.topic_draft.topic.text, "Employment");
        press(&mut runtime, "briefing-topic-preview");
        assert!(has(&runtime, "briefing-topic-save"));
        assert!(runtime.state.briefing.topic_rules().is_empty());
        assert!(runtime.elements().iter().any(|e| {
            e.text
                .as_deref()
                .is_some_and(|s| s.contains("matching reviewed events"))
        }));
        paste(&mut runtime, "briefing-topic-term", " policy");
        assert!(!has(&runtime, "briefing-topic-save"));
        runtime.update(|s, _| s.briefing_save_topic());
        assert!(runtime.state.briefing.topic_rules().is_empty());
        press(&mut runtime, "briefing-topic-preview");
        press(&mut runtime, "briefing-topic-save");
        assert_eq!(runtime.state.briefing.topic_rules().len(), 1);
        assert_eq!(runtime.state.briefing.overview(), overview);
        press(&mut runtime, "briefing-topic-pause-1");
        assert!(runtime.state.briefing.topic_rules()[0].paused);
        press(&mut runtime, "briefing-topic-pause-1");
        assert!(!runtime.state.briefing.topic_rules()[0].paused);
        press(&mut runtime, "briefing-topic-reset");
        assert_eq!(runtime.state.briefing.topic_rules().len(), 1);
        press(&mut runtime, "briefing-topic-reset-cancel");
        assert_eq!(runtime.state.briefing.topic_rules().len(), 1);
        press(&mut runtime, "briefing-topic-reset");
        press(&mut runtime, "briefing-topic-reset-confirm");
        assert!(runtime.state.briefing.topic_rules().is_empty());
        assert!(has(&runtime, "briefing-topic-toggle"));
        runtime.update(|s, _| s.briefing_show_overview());
        frame(&mut runtime);
        assert!(!has(&runtime, "briefing-topic-toggle"));
    }
}

#[test]
fn reset_remains_available_after_removing_the_last_rule_with_dismissals() {
    let mut state = State::default();
    state.open_briefing();
    state.briefing_show_following();
    state.briefing.topic_draft.name.text = "Employment".into();
    state.briefing.topic_draft.topic.text = "Employment".into();
    state.briefing_preview_topic();
    state.briefing_save_topic();
    state.briefing_unfollow(1);
    let mut runtime = Runtime::new(state, crate::ui::view, (1280.0, 640.0), Env::new(true, 1.0));
    runtime.on_key = Some(crate::ui::on_key);
    frame(&mut runtime);
    press(&mut runtime, "briefing-topic-toggle");
    press(&mut runtime, "briefing-topic-remove-1");
    assert!(runtime.state.briefing.topic_rules().is_empty());
    assert!(has(&runtime, "briefing-topic-reset"));
    press(&mut runtime, "briefing-topic-reset");
    press(&mut runtime, "briefing-topic-reset-confirm");
    assert!(!runtime.state.briefing.has_topic_preferences());
}

#[test]
fn topic_fields_share_columns_only_when_the_form_has_room() {
    for (width, horizontal) in [
        (960.0, true),
        (1280.0, true),
        (1100.0, false),
        (360.0, false),
    ] {
        let mut state = State::default();
        state.open_briefing();
        state.briefing_show_following();
        state.briefing.topic_rules_open = true;
        let mut runtime = Runtime::new(state, crate::ui::view, (width, 640.0), Env::new(true, 1.0));
        frame(&mut runtime);
        let rect = |key: &str| {
            runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                .expect("topic field exists")
                .rect
        };
        for (first, second) in [
            ("briefing-topic-name", "briefing-topic-term"),
            ("briefing-topic-aliases", "briefing-topic-exclusions"),
        ] {
            let a = rect(first);
            let b = rect(second);
            if horizontal {
                assert!((a[1] - b[1]).abs() < 1.0, "width {width}: {a:?} {b:?}");
                assert!((a[2] - b[2]).abs() < 1.0);
                assert!(a[0] < b[0]);
            } else {
                assert!((a[0] - b[0]).abs() < 1.0, "width {width}: {a:?} {b:?}");
                assert!(a[1] < b[1]);
            }
        }
    }
}
