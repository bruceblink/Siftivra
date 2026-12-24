use std::collections::HashMap;

use rune::{Env, Runtime};
use siftivra_core::feed::FeedItem;

use super::super::{ui_geometry::DETAIL_CONTENT_INSET, view};
use crate::design_system::Appearance;
use crate::feed::FeedStatus;
use crate::history_state::history_fixture_scene;
use crate::state::State;

fn loaded_event_state(appearance: Appearance, selected: bool) -> State {
    let mut state = State::default();
    history_fixture_scene(&mut state);
    state.appearance = appearance;
    state.selected_item = selected.then(|| "history-fixture-article".to_owned());

    if selected {
        let rows = (1..=6)
            .map(|index| {
                let id = format!("event-row-{index:02}");
                FeedItem::new(
                    &id,
                    format!("Registered article {index:02}"),
                    format!("https://example.test/{id}"),
                    "2026-12-20T03:00:00Z",
                    "history-source",
                )
            })
            .collect::<Vec<_>>();
        let mut session = siftivra_core::archive::Session::new("event".to_owned())
            .expect("the event fixture identity is valid");
        let request = session.start().expect("the first event page starts");
        session
            .apply(
                &request,
                siftivra_core::archive::Page {
                    requested_event_id: "event".to_owned(),
                    identity: siftivra_core::archive::Identity {
                        canonical_id: "canonical-event".to_owned(),
                        registered_at_ms: 1_780_000_000_000,
                    },
                    limit: siftivra_core::archive::PAGE_LIMIT,
                    raw_count: rows.len(),
                    rows: rows
                        .iter()
                        .map(|item| siftivra_core::archive::Row {
                            key: Some(item.id.clone()),
                            visible: true,
                        })
                        .collect(),
                    next: Some("event-row-06".to_owned()),
                },
            )
            .expect("the first event page validates");
        state.history_event_session = Some(session);
        state.history_event_id = Some("event".to_owned());
        state.history_event_article_id = Some("history-fixture-article".to_owned());
        state.history_event_items = rows;
        state.history_event_view_start = 4;
        state.status = FeedStatus::HistoryEventRefreshed;
    }

    state
}

fn rendered_bounds(state: State, size: (f32, f32)) -> HashMap<String, [f32; 4]> {
    let mut runtime = Runtime::new(state, view, size, Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key.map(|key| (key, element.rect)))
        .collect()
}

fn bounds<'a>(elements: &'a HashMap<String, [f32; 4]>, key: &str) -> &'a [f32; 4] {
    elements
        .get(key)
        .unwrap_or_else(|| panic!("missing rendered element {key}"))
}

fn assert_close(actual: f32, expected: f32, description: &str) {
    assert!(
        (actual - expected).abs() <= 1.0,
        "{description} differs by {:.2} pt",
        (actual - expected).abs()
    );
}

fn assert_right_edge_aligned(preview: &[f32; 4], event: &[f32; 4], sources: &[f32; 4]) {
    assert_close(
        preview[0] + preview[2],
        event[0] + event[2],
        "article and event right edges",
    );
    assert_close(
        preview[0] + preview[2],
        sources[0] + sources[2],
        "article and sources right edges",
    );
}

#[test]
fn history_inspector_cards_align_across_selection_theme_and_width() {
    for size in [(1280.0, 720.0), (960.0, 640.0)] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            for selected in [false, true] {
                let elements = rendered_bounds(loaded_event_state(appearance, selected), size);
                let event = bounds(&elements, "history-event-detail");
                let reading = bounds(&elements, "reading-summary");
                let sources = bounds(&elements, "source-summary");
                let content = if selected {
                    bounds(&elements, "article-preview")
                } else {
                    bounds(&elements, "detail-empty")
                };
                assert_close(content[0], event[0], "article and event left edges");
                assert_close(reading[0], event[0], "reading and event left edges");
                assert_right_edge_aligned(content, event, sources);

                let detail = bounds(&elements, "detail-inspector");
                assert_close(
                    content[0] - detail[0],
                    DETAIL_CONTENT_INSET,
                    "shared inspector content inset",
                );
                assert_close(
                    detail[0] + detail[2] - (content[0] + content[2]),
                    DETAIL_CONTENT_INSET,
                    "shared inspector trailing inset",
                );

                if size.0 >= 1200.0 {
                    assert_close(
                        bounds(&elements, "article-detail-header")[1],
                        36.0,
                        "wide Article header top edge",
                    );
                }
                if selected {
                    assert_close(
                        bounds(&elements, "detail-reading-save")[3],
                        36.0,
                        "article reading control height",
                    );
                    let previous = bounds(&elements, "history-event-previous-loaded");
                    let next = bounds(&elements, "history-event-next");
                    assert_close(previous[3], 36.0, "event navigation control height");
                    assert_close(next[3], previous[3], "event navigation control heights");
                    assert_close(next[1], previous[1], "event navigation control row");
                    assert!(
                        previous[0] + previous[2] <= next[0],
                        "event controls remain in a left-aligned row"
                    );
                }
            }
        }
    }
}
