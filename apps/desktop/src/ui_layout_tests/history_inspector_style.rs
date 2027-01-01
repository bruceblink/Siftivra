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

fn rendered_bounds_after_scroll(
    state: State,
    size: (f32, f32),
    scroll_key: &str,
    offset: f32,
) -> HashMap<String, [f32; 4]> {
    let mut runtime = Runtime::new(state, view, size, Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.update(|_, tx| tx.scroll_to_y(scroll_key, offset));
    runtime.frame(1.0 / 60.0);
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

fn history_state_with_long_event_rows(appearance: Appearance) -> State {
    let mut state = loaded_event_state(appearance, true);
    let long_title = "W".repeat(490);
    state.history_event_items = (1..=2)
        .map(|index| {
            let id = format!("long-event-row-{index}");
            FeedItem::new(
                &id,
                long_title.clone(),
                format!("https://example.test/{id}"),
                "2026-12-20T03:00:00Z",
                "history-source",
            )
        })
        .collect();
    state.history_event_view_start = 0;
    state
}

fn history_state_on_last_event_page(appearance: Appearance) -> State {
    let mut state = loaded_event_state(appearance, true);
    state.history_event_view_start = 4;
    state.history_event_items = (1..=6)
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
        .collect();
    state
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
                    DETAIL_CONTENT_INSET + crate::ui_kit::SECONDARY_INSET,
                    "shared inspector content inset",
                );
                assert_close(
                    detail[0] + detail[2] - (content[0] + content[2]),
                    DETAIL_CONTENT_INSET + crate::ui_kit::SECONDARY_INSET,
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

#[test]
fn wide_history_header_and_summaries_stay_inside_the_rail_when_event_rows_are_long() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        let size = (1280.0, 720.0);
        let elements = rendered_bounds(history_state_with_long_event_rows(appearance), size);
        let header = bounds(&elements, "article-detail-header");
        let inspector = bounds(&elements, "detail-inspector");
        let event = bounds(&elements, "history-event-detail");
        let reading = bounds(&elements, "reading-summary");
        let sources = bounds(&elements, "source-summary");
        let article = bounds(&elements, "article-preview");

        assert_close(header[1], 36.0, "wide History Article header top edge");
        assert!(
            event[1] >= header[1] + header[3],
            "event content follows the fixed Article header"
        );
        assert!(
            reading[1] >= event[1],
            "reading summary follows the event content region"
        );
        assert_close(
            reading[1] + reading[3],
            inspector[1] + inspector[3],
            "reading summary bottom edge",
        );
        assert_close(
            sources[1] + sources[3],
            inspector[1] + inspector[3],
            "source summary bottom edge",
        );
        assert!(
            (-1.0..=40.0).contains(&(event[1] - (article[1] + article[3]))),
            "long loaded event begins directly under article metadata"
        );
    }
}

#[test]
fn compact_history_keeps_article_header_stuck_and_feed_reachable_by_workspace_scroll() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        let top = rendered_bounds(history_state_on_last_event_page(appearance), (960.0, 640.0));
        let inspector = bounds(&top, "detail-inspector");
        let reading = bounds(&top, "reading-summary");
        let sources = bounds(&top, "source-summary");
        assert_close(
            reading[1] + reading[3],
            inspector[1] + inspector[3],
            "compact Reading summary bottom edge",
        );
        assert_close(
            sources[1] + sources[3],
            inspector[1] + inspector[3],
            "compact Sources summary bottom edge",
        );

        let bottom = rendered_bounds_after_scroll(
            history_state_on_last_event_page(appearance),
            (960.0, 640.0),
            "workspace-content",
            810.0,
        );
        assert_close(
            bounds(&bottom, "article-detail-header")[1],
            36.0,
            "compact History Article header stays at the scroll viewport top",
        );
        assert!(bottom.contains_key("history-event-previous-loaded"));
        assert!(bottom.contains_key("history-event-next"));
        let event_previous = bounds(&bottom, "history-event-previous-loaded");
        let event_next = bounds(&bottom, "history-event-next");
        let summaries_top =
            bounds(&bottom, "reading-summary")[1].min(bounds(&bottom, "source-summary")[1]);
        assert!(event_previous[1] >= 36.0);
        assert!(event_previous[1] + event_previous[3] <= summaries_top);
        assert!(event_next[1] + event_next[3] <= summaries_top);

        let top = rendered_bounds_after_scroll(
            history_state_on_last_event_page(appearance),
            (960.0, 640.0),
            "workspace-content",
            0.0,
        );
        assert!(
            bounds(&top, "item-history-fixture-article")[1] >= 36.0,
            "the feed remains reachable in the same workspace scroll viewport"
        );
    }
}

#[test]
fn wide_history_event_wheel_keeps_paging_controls_above_the_fixed_summary() {
    let mut runtime = Runtime::new(
        history_state_on_last_event_page(Appearance::Dark),
        view,
        (1280.0, 720.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    let initial = runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key.map(|key| (key, element.rect)))
        .collect::<HashMap<_, _>>();
    let scroll = bounds(&initial, "history-inspector-scroll");
    let next_before = bounds(&initial, "history-event-next");
    assert!(
        next_before[1] > scroll[1] + scroll[3],
        "the load-next action begins below the event scroll viewport before scrolling"
    );

    for _ in 0..3 {
        runtime.wheel(scroll[0] + 100.0, scroll[1] + 100.0, -800.0);
        runtime.frame(1.0 / 60.0);
    }
    let after = runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key.map(|key| (key, element.rect)))
        .collect::<HashMap<_, _>>();
    let scrolled = bounds(&after, "history-inspector-scroll");
    let next = bounds(&after, "history-event-next");
    let previous = bounds(&after, "history-event-previous-loaded");
    let row = bounds(&after, "history-event-row-event-row-06");
    let summaries_top =
        bounds(&after, "reading-summary")[1].min(bounds(&after, "source-summary")[1]);

    assert!(next[1] < next_before[1], "wheel input moves the event list");
    assert!(next[1] >= scrolled[1] - 1.0);
    assert!(next[1] + next[3] <= scrolled[1] + scrolled[3] + 1.0);
    assert!(previous[1] + previous[3] <= summaries_top);
    assert!(next[1] + next[3] <= summaries_top);
    assert!(row[1] < scrolled[1] + scrolled[3] && row[1] + row[3] > scrolled[1]);
}

#[test]
fn wide_history_keeps_summaries_at_bottom_and_centers_the_empty_article() {
    for size in [(1280.0, 720.0), (1280.0, 900.0), (1920.0, 1080.0)] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let elements = rendered_bounds(loaded_event_state(appearance, false), size);
            let inspector = bounds(&elements, "detail-inspector");
            let header = bounds(&elements, "article-detail-header");
            let content = bounds(&elements, "article-detail-content");
            let empty = bounds(&elements, "detail-empty");
            let reading = bounds(&elements, "reading-summary");
            let sources = bounds(&elements, "source-summary");

            assert_close(header[1], 36.0, "wide empty Article header top edge");
            assert_close(
                empty[1] + empty[3] / 2.0,
                content[1] + content[3] / 2.0,
                "empty Article state remains centered",
            );
            assert_close(
                reading[1] + reading[3],
                inspector[1] + inspector[3],
                "wide empty Reading summary bottom edge",
            );
            assert_close(
                sources[1] + sources[3],
                inspector[1] + inspector[3],
                "wide empty Sources summary bottom edge",
            );

            let selected = rendered_bounds(loaded_event_state(appearance, true), size);
            let selected_rail = bounds(&selected, "detail-inspector");
            let selected_header = bounds(&selected, "article-detail-header");
            let article = bounds(&selected, "article-preview");
            let event = bounds(&selected, "history-event-detail");
            let selected_reading = bounds(&selected, "reading-summary");
            let selected_sources = bounds(&selected, "source-summary");
            assert_close(
                selected_header[1],
                36.0,
                "wide selected Article header top edge",
            );
            assert!(
                (-1.0..=40.0).contains(&(event[1] - (article[1] + article[3]))),
                "selected event follows article metadata"
            );
            assert_close(
                selected_reading[1] + selected_reading[3],
                selected_rail[1] + selected_rail[3],
                "wide selected Reading summary bottom edge",
            );
            assert_close(
                selected_sources[1] + selected_sources[3],
                selected_rail[1] + selected_rail[3],
                "wide selected Sources summary bottom edge",
            );
        }
    }
}
