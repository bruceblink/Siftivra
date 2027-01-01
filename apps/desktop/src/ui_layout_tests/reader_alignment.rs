use std::collections::HashMap;

use rune::{Env, Runtime};
use siftivra_core::feed::FeedItem;

use super::{detail_panel, sidebar, view};
use crate::design_system::{Appearance, ThemeTokens};
use crate::state::State;
use crate::ui_kit::{CONTENT_INSET, SECONDARY_INSET};

fn state(appearance: Appearance) -> State {
    let item = FeedItem::new(
        "alignment",
        "A long synthetic title about resilient systems and their changing requirements",
        "https://example.test/article",
        "2026-12-23T10:00:00Z",
        "engineering",
    );
    State {
        appearance,
        selected_item: Some(item.id.clone()),
        feed_items: vec![item],
        ..State::default()
    }
}

fn bounds(runtime: &Runtime<State>) -> HashMap<String, [f32; 4]> {
    runtime
        .elements()
        .into_iter()
        .filter(|e| !e.exiting)
        .filter_map(|e| e.key.map(|key| (key, e.rect)))
        .collect()
}

fn x(elements: &HashMap<String, [f32; 4]>, key: &str) -> f32 {
    elements.get(key).unwrap_or_else(|| panic!("missing {key}"))[0]
}

fn close(actual: f32, expected: f32, label: &str) {
    assert!(
        (actual - expected).abs() < 1.0,
        "{label}: {actual} != {expected}"
    );
}

#[test]
fn reader_primary_and_secondary_origins_match_in_both_themes() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        for width in [960.0, 1280.0, 1600.0] {
            let mut runtime =
                Runtime::new(state(appearance), view, (width, 900.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = bounds(&runtime);
            let title = x(&elements, "workspace-title");
            let viewport = elements["feed-items"];
            let filters = elements["feed-filters-toolbar"];
            close(viewport[0], filters[0] + SECONDARY_INSET, "result inset");
            close(
                viewport[0] + viewport[2],
                filters[0] + filters[2],
                "result trailing edge",
            );
            close(
                x(&elements, "item-title-alignment"),
                viewport[0] + SECONDARY_INSET,
                "article title",
            );
            for key in [
                "workspace-description",
                "workspace-status",
                "feed-time-toolbar",
                "feed-filters-toolbar",
            ] {
                close(x(&elements, key), title + SECONDARY_INSET, key);
            }
            close(
                x(&elements, "item-metadata-alignment"),
                viewport[0] + 2.0 * SECONDARY_INSET,
                "article metadata",
            );
            if width >= 1280.0 {
                let article = x(&elements, "article-header-title");
                close(
                    x(&elements, "article-content-title"),
                    article,
                    "article content title",
                );
                close(
                    x(&elements, "article-content-source"),
                    article + SECONDARY_INSET,
                    "article source",
                );
                close(
                    x(&elements, "article-reading-toolbar"),
                    article + SECONDARY_INSET,
                    "article actions",
                );
                close(
                    x(&elements, "article-detail-content"),
                    article - CONTENT_INSET,
                    "article content edge",
                );
            }
        }
    }
}

#[test]
fn navigation_rows_share_height_and_text_origin() {
    fn view_sidebar(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        sidebar(state, ThemeTokens::for_mode(state.appearance), false, 240.0)
    }
    for appearance in [Appearance::Light, Appearance::Dark] {
        let mut runtime = Runtime::new(
            state(appearance),
            view_sidebar,
            (240.0, 900.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let elements = bounds(&runtime);
        let baseline = elements["workspace-feed"];
        let label = x(&elements, "workspace-feed-label");
        for key in [
            "workspace-briefing",
            "source-all",
            "account-open",
            "settings-open",
        ] {
            close(elements[key][3], baseline[3], "navigation height");
            close(
                x(&elements, &format!("{key}-label")),
                label,
                "navigation text",
            );
        }
    }
}

#[test]
fn narrow_article_actions_and_long_title_remain_inside_the_panel() {
    fn view_detail(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        detail_panel(
            state.feed_items.first(),
            state,
            ThemeTokens::for_mode(state.appearance),
        )
    }
    for appearance in [Appearance::Light, Appearance::Dark] {
        let mut runtime = Runtime::new(
            state(appearance),
            view_detail,
            (320.0, 900.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let elements = bounds(&runtime);
        for key in [
            "detail-reading-save",
            "detail-reading-read",
            "detail-reading-hide",
            "detail-open",
        ] {
            let rect = elements[key];
            assert!(
                rect[0] >= 0.0 && rect[0] + rect[2] <= 321.0,
                "{key}: {rect:?}"
            );
        }
        assert!(elements["article-content-title"][2] <= 320.0 - 2.0 * CONTENT_INSET + 1.0);
    }
}

#[test]
fn narrow_selected_row_keeps_status_and_save_visible() {
    fn view_row(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        crate::reading_ui::feed_item_row(
            &state.feed_items[0],
            state.selected_item.as_deref(),
            state,
            ThemeTokens::for_mode(state.appearance),
        )
    }
    for appearance in [Appearance::Light, Appearance::Dark] {
        for selected in [false, true] {
            let mut state = state(appearance);
            if !selected {
                state.selected_item = None;
            }
            state.feed_items[0]
                .source_ids
                .insert("Very long source name".repeat(8));
            let mut runtime = Runtime::new(state, view_row, (320.0, 180.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = bounds(&runtime);
            let title = elements["item-title-alignment"];
            let source = elements["item-meta-source-alignment"];
            let status = elements["item-meta-status-alignment"];
            close(title[0], SECONDARY_INSET, "title inset");
            close(source[0], title[0] + SECONDARY_INSET, "metadata inset");
            assert!(source[0] + source[2] <= status[0] + 1.0);
            assert!(status[0] + status[2] <= 320.0 - SECONDARY_INSET + 1.0);
            if selected {
                let save = elements["reading-save-alignment"];
                assert!(status[0] + status[2] <= save[0] + 1.0);
                close(
                    save[0] + save[2],
                    320.0 - SECONDARY_INSET,
                    "save trailing edge",
                );
            }
        }
    }
}

#[test]
fn empty_and_search_results_keep_the_filter_boundary() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        for query in ["systems", "no matching synthetic article"] {
            let mut state = state(appearance);
            state.filter_text = rune::TextEdit::new(query);
            let mut runtime = Runtime::new(state, view, (1280.0, 900.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = bounds(&runtime);
            let filters = elements["feed-filters-toolbar"];
            let results = elements["feed-items"];
            close(
                results[0],
                filters[0] + SECONDARY_INSET,
                "results left edge",
            );
            close(
                results[0] + results[2],
                filters[0] + filters[2],
                "results right edge",
            );
            if query.starts_with("no ") {
                let empty = elements["empty-state"];
                close(empty[0], results[0], "empty result left edge");
                close(
                    empty[0] + empty[2],
                    results[0] + results[2],
                    "empty result right edge",
                );
            } else {
                let row = elements["item-alignment"];
                close(row[0], results[0], "selected row left edge");
                close(
                    row[0] + row[2],
                    results[0] + results[2],
                    "selected row right edge",
                );
            }
        }
    }
}

#[test]
fn history_results_follow_the_same_filter_inset() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        let mut state = State::default();
        crate::history_state::history_fixture_scene(&mut state);
        state.appearance = appearance;
        let mut runtime = Runtime::new(state, view, (1280.0, 900.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let elements = bounds(&runtime);
        let filters = elements["feed-toolbar"];
        let results = elements["feed-items"];
        close(
            results[0],
            filters[0] + SECONDARY_INSET,
            "history results left edge",
        );
        close(
            results[0] + results[2],
            filters[0] + filters[2],
            "history results right edge",
        );
    }
}
