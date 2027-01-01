use super::{Appearance, Runtime, State, runtime};

fn rect(runtime: &Runtime<State>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn assert_gutters(runtime: &Runtime<State>, width: f32, prefix: &str, title: &str) {
    let page = rect(runtime, "briefing-page");
    let elements = runtime.elements();
    let right_edge = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("briefing-workspace-divider") && !e.exiting)
        .map_or(page[0] + page[2], |e| e.rect[0]);
    let title = elements
        .iter()
        .find(|e| e.text.as_deref() == Some(title) && !e.exiting)
        .expect("group title exists");
    let cards: Vec<_> = elements
        .iter()
        .filter(|element| {
            !element.exiting
                && element
                    .key
                    .as_deref()
                    .is_some_and(|key| key.starts_with(prefix))
        })
        .collect();
    assert!(!cards.is_empty(), "{width} {prefix}");
    for card in cards {
        let left = card.rect[0] - page[0];
        let right = right_edge - card.rect[0] - card.rect[2];
        assert!(
            (left - right).abs() < 0.1,
            "{width} {:?}: left {left}, right {right}, card {:?}",
            card.key,
            card.rect
        );
        assert!(
            (title.rect[0] - card.rect[0]).abs() < 0.1,
            "{width} {prefix} title"
        );
    }
}

#[test]
fn briefing_cards_have_symmetric_gutters() {
    for width in [1280.0, 1440.0, 1920.0, 720.0, 960.0] {
        let mut runtime = runtime(width, Appearance::Light);
        for (prefix, title) in [
            ("briefing-card-correction-", "Corrections and new evidence"),
            ("briefing-card-change-", "Important changes"),
            ("briefing-card-trend-", "Long-term trends"),
        ] {
            assert_gutters(&runtime, width, prefix, title);
        }
        runtime.state.briefing_follow(1);
        runtime.state.briefing_show_following();
        runtime.invalidate();
        runtime.frame(0.0);
        assert_gutters(&runtime, width, "briefing-card-following-", "Your events");
    }
}
