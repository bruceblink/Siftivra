use super::{Key, KeyEvent, Mods, Runtime, State, key, runtime};
use crate::briefing::TimelineOrder;
use crate::design_system::Appearance;

fn element(runtime: &Runtime<State>, key: &str) -> rune::ElementInfo {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
}

fn tab_to(runtime: &mut Runtime<State>, target: &str) {
    for _ in 0..160 {
        key(runtime, Key::Tab);
        if runtime
            .elements()
            .iter()
            .any(|element| element.focused && element.key.as_deref() == Some(target))
        {
            return;
        }
    }
    panic!("Tab did not reach {target}");
}

fn settle(runtime: &mut Runtime<State>) {
    for _ in 0..12 {
        runtime.frame(1.0 / 60.0);
    }
}

#[test]
fn timeline_order_is_keyboard_accessible_and_preserves_review_and_selection() {
    for width in [480.0, 1280.0] {
        let mut runtime = runtime(width, Appearance::Dark);
        let briefing = &mut runtime.state.briefing;
        briefing.select_event(1);
        briefing.compact_detail = briefing.compact_layout;
        let timeline = briefing.selected_detail().unwrap().timeline;
        let oldest = timeline.first().unwrap().key;
        let newest = timeline.last().unwrap().key;
        briefing.select_update(oldest);
        briefing.acknowledge(newest);
        let before = briefing.selected_detail().unwrap().timeline;
        runtime.invalidate();
        runtime.frame(0.0);
        assert_eq!(
            runtime.state.briefing.timeline_order,
            TimelineOrder::OldestFirst
        );
        let key_for = |prefix: &str, key: siftivra_core::briefing::UpdateKey| {
            format!("{prefix}-{}-{}-{}", key.event, key.node, key.version)
        };
        let position =
            |rt: &Runtime<State>, key| element(rt, &key_for("timeline-time", key)).rect[1];
        assert!(position(&runtime, oldest) < position(&runtime, newest));
        tab_to(&mut runtime, "briefing-timeline-newest");
        runtime.key(KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        settle(&mut runtime);
        assert_eq!(
            runtime.state.briefing.timeline_order,
            TimelineOrder::NewestFirst
        );
        assert_eq!(runtime.state.briefing.selected_event, Some(1));
        assert_eq!(runtime.state.briefing.selected_update, Some(oldest));
        assert_eq!(
            runtime.state.briefing.selected_detail().unwrap().timeline,
            before
        );
        assert!(position(&runtime, newest) < position(&runtime, oldest));
        assert!(
            element(&runtime, &key_for("timeline-checkpoint", newest))
                .text
                .is_some()
        );
        assert!(element(&runtime, "briefing-timeline-newest").item_selected);

        runtime.state.briefing.select_event(2);
        runtime.invalidate();
        runtime.frame(0.0);
        assert_eq!(
            runtime.state.briefing.timeline_order,
            TimelineOrder::NewestFirst
        );
        runtime.state.briefing.select_event(1);
        runtime.invalidate();
        runtime.frame(0.0);
        settle(&mut runtime);
        assert!(position(&runtime, newest) < position(&runtime, oldest));
        tab_to(&mut runtime, "briefing-timeline-oldest");
        key(&mut runtime, Key::Enter);
        settle(&mut runtime);
        assert_eq!(
            runtime.state.briefing.timeline_order,
            TimelineOrder::OldestFirst
        );
        assert!(position(&runtime, oldest) < position(&runtime, newest));
        assert!(
            element(&runtime, &key_for("timeline-checkpoint", newest))
                .text
                .is_some()
        );
    }
}

#[test]
fn timeline_aligns_time_rail_and_heading_in_chronological_order() {
    for width in [480.0, 720.0, 960.0, 1280.0, 1600.0] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let mut runtime = runtime(width, appearance);
            runtime.state.briefing.select_event(1);
            runtime.state.briefing.compact_detail = runtime.state.briefing.compact_layout;
            let detail = runtime.state.briefing.selected_detail().unwrap();
            assert!(detail.timeline.len() >= 2);
            runtime.invalidate();
            runtime.frame(0.0);
            let mut previous: Option<(f32, f32, f32, u64)> = None;
            for update in &detail.timeline {
                let key = update.key;
                let id = format!("{}-{}-{}", key.event, key.node, key.version);
                let time = element(&runtime, &format!("timeline-time-{id}"));
                let dot = element(&runtime, &format!("timeline-dot-{id}"));
                let rail = element(&runtime, &format!("timeline-rail-{id}"));
                let title = element(&runtime, &format!("timeline-kind-{id}"));
                assert_eq!(
                    time.text.as_deref(),
                    Some(crate::display_time::timestamp(update.occurred_ms).as_str())
                );
                assert_eq!(title.role, "heading");
                assert!(time.rect[0] + time.rect[2] <= dot.rect[0], "{width}");
                assert!(dot.rect[0] + dot.rect[2] <= title.rect[0], "{width}");
                let dot_center = dot.rect[1] + dot.rect[3] / 2.0;
                assert!(
                    (dot_center - (time.rect[1] + time.rect[3] / 2.0)).abs() < 2.0,
                    "{width}: time {time:?}, dot {dot:?}"
                );
                assert!(
                    (dot_center - (title.rect[1] + 11.0)).abs() < 2.0,
                    "{width}: title {title:?}, dot {dot:?}"
                );
                let rail_x = rail.rect[0] + rail.rect[2] / 2.0;
                if let Some((bottom, x, y, occurred)) = previous {
                    assert!((bottom - rail.rect[1]).abs() < 0.1, "{width}: rail gap");
                    assert!((x - rail_x).abs() < 0.1 && y < dot_center, "{width}");
                    assert!(occurred <= update.occurred_ms);
                }
                previous = Some((
                    rail.rect[1] + rail.rect[3],
                    rail_x,
                    dot_center,
                    update.occurred_ms,
                ));
            }
        }
    }
}

#[test]
fn timeline_controls_fit_and_update_actions_wrap_when_needed() {
    for width in [480.0, 720.0, 960.0, 1280.0] {
        let mut runtime = runtime(width, Appearance::Light);
        runtime.state.briefing.select_event(1);
        runtime.state.briefing.compact_detail = runtime.state.briefing.compact_layout;
        let detail = runtime.state.briefing.selected_detail().unwrap();
        let old = detail.timeline.first().unwrap().key;
        runtime.invalidate();
        runtime.frame(0.0);
        let title = element(&runtime, "briefing-timeline-title").rect;
        let order = element(&runtime, "briefing-timeline-order").rect;
        assert!(title[0] + title[2] <= order[0], "{width}");
        assert!(order[0] + order[2] <= width, "{width}");
        let id = format!("{}-{}-{}", old.event, old.node, old.version);
        let view = element(&runtime, &format!("timeline-select-{id}")).rect;
        let review = element(&runtime, &format!("timeline-review-{id}")).rect;
        let content = element(&runtime, &format!("timeline-content-{id}")).rect;
        assert!(view[0] >= content[0] && review[0] >= content[0], "{width}");
        assert!(
            review[0] + review[2] <= content[0] + content[2] + 0.1,
            "{width}"
        );
        if width == 480.0 {
            assert!(view[1] + view[3] <= review[1], "{width}");
        } else if width == 1280.0 {
            assert!((view[1] - review[1]).abs() < 0.1, "{width}");
        }
    }
}
