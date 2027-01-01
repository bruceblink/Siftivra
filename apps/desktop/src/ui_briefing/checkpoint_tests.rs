use super::{has, runtime};
use crate::briefing::BriefingDay;
use crate::design_system::Appearance;

#[test]
fn checkpoint_marks_only_the_latest_visible_acknowledged_version() {
    for width in [720.0, 1280.0] {
        let mut runtime = runtime(width, Appearance::Light);
        let briefing = &mut runtime.state.briefing;
        briefing.set_day(BriefingDay::Yesterday);
        briefing.select_event(1);
        let old = briefing.selected_detail().unwrap().card.update.key;
        briefing.set_day(BriefingDay::Today);
        briefing.select_event(1);
        let new = briefing.selected_detail().unwrap().card.update.key;
        briefing.compact_detail = briefing.compact_layout;
        runtime.invalidate();
        runtime.frame(0.0);
        let marker = |key: siftivra_core::briefing::UpdateKey| {
            format!(
                "timeline-checkpoint-{}-{}-{}",
                key.event, key.node, key.version
            )
        };
        assert!(!has(&runtime, &marker(old)) && !has(&runtime, &marker(new)));

        runtime.state.briefing.acknowledge(old);
        runtime.invalidate();
        runtime.frame(0.0);
        assert!(has(&runtime, &marker(old)), "width {width}");
        assert!(!has(&runtime, &marker(new)));
        assert!(
            !runtime
                .state
                .briefing
                .selected_detail()
                .unwrap()
                .card
                .update
                .seen
        );

        runtime.state.briefing.acknowledge(new);
        runtime.state.briefing.acknowledge(old);
        runtime.invalidate();
        runtime.frame(0.0);
        assert!(has(&runtime, &marker(new)));
        assert!(!has(&runtime, &marker(old)));

        runtime.state.briefing.set_day(BriefingDay::Yesterday);
        runtime.state.briefing.select_event(1);
        runtime.state.briefing.compact_detail = runtime.state.briefing.compact_layout;
        runtime.invalidate();
        runtime.frame(0.0);
        assert!(has(&runtime, &marker(old)));
        assert!(!has(&runtime, &marker(new)));
    }
}

#[test]
fn checkpoint_does_not_follow_acknowledgement_order_or_selection() {
    let mut runtime = runtime(1280.0, Appearance::Dark);
    let briefing = &mut runtime.state.briefing;
    briefing.set_day(BriefingDay::Yesterday);
    briefing.select_event(1);
    let old = briefing.selected_detail().unwrap().card.update.key;
    briefing.set_day(BriefingDay::Today);
    briefing.select_event(1);
    let new = briefing.selected_detail().unwrap().card.update.key;
    briefing.acknowledge(new);
    briefing.acknowledge(old);
    briefing.select_update(old);
    runtime.invalidate();
    runtime.frame(0.0);
    let marker = format!(
        "timeline-checkpoint-{}-{}-{}",
        new.event, new.node, new.version
    );
    let element = runtime
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(&marker) && !e.exiting)
        .unwrap();
    assert!(!element.focusable);
    assert_eq!(runtime.state.briefing.selected_update, Some(old));
}
