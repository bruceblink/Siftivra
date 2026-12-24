use rune::{Env, Runtime};
use siftivra_core::feed::FeedItem;

use crate::feed::source_catalog::{CatalogSource, SourceCatalog};
use crate::state::{FEED_ROW_HEIGHT, FeedColumnFilter, State};

fn article(index: usize, source: &str) -> FeedItem {
    FeedItem::new(
        format!("item-{index}"),
        format!("Article {index}"),
        format!("https://example.test/articles/{index}"),
        "2026-12-23T00:00:00Z",
        source,
    )
}

fn filtered_state(by_column: bool) -> State {
    let sources = [("a", "tech"), ("b", "world")]
        .into_iter()
        .map(|(id, column)| CatalogSource {
            id: id.into(),
            name: id.into(),
            title: None,
            disabled: false,
            column: Some(column.into()),
            column_name: None,
            source_type: "normal".into(),
        })
        .collect();
    State {
        feed_items: (0..100)
            .map(|i| article(i, if i % 2 == 0 { "a" } else { "b" }))
            .collect(),
        displayed_source_catalog: Some(SourceCatalog {
            sources,
            columns: vec![],
        }),
        selected_source: if by_column { "all" } else { "a" }.into(),
        feed_column_filter: if by_column {
            FeedColumnFilter::Column("tech".into())
        } else {
            FeedColumnFilter::All
        },
        ..State::default()
    }
}

fn frame(runtime: &mut Runtime<State>) {
    for _ in 0..12 {
        runtime.frame(1.0 / 60.0);
    }
}

fn row_y(runtime: &Runtime<State>, id: &str) -> Option<f32> {
    let key = format!("item-{id}");
    runtime
        .elements()
        .into_iter()
        .find(|element| !element.exiting && element.key.as_deref() == Some(&key))
        .map(|element| element.rect[1])
}

fn focused_key(runtime: &Runtime<State>) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.focused)
        .and_then(|element| element.key)
}

#[test]
fn scope_change_then_refresh_keeps_the_rendered_anchor() {
    for steps in 1..=4 {
        for filter in ["column-tech", "column-world", "type", "source", "search"] {
            let mut state = filtered_state(false);
            state.selected_source = "all".into();
            state.displayed_source_catalog.as_mut().unwrap().sources[1].source_type =
                "hottest".into();
            let mut runtime = Runtime::new(
                state,
                crate::ui::view,
                (1920.0, 1080.0),
                Env::new(true, 1.0),
            );
            frame(&mut runtime);
            runtime.update(|_, tx| {
                tx.scroll_to_instant("feed-items", 0.0, (30.0 * FEED_ROW_HEIGHT + 17.0) as f32)
            });
            frame(&mut runtime);
            match filter {
                "column-tech" => runtime.update(|state, _| {
                    state.select_feed_column(FeedColumnFilter::Column("tech".into()))
                }),
                "column-world" => runtime.update(|state, _| {
                    state.select_feed_column(FeedColumnFilter::Column("world".into()))
                }),
                "type" => runtime.update(|state, _| {
                    state.select_feed_type(crate::state::FeedTypeFilter::Hottest)
                }),
                "source" => runtime.update(|state, _| state.select_source("b")),
                "search" => {
                    runtime.click("global-search");
                    runtime.paste("Article 3");
                }
                _ => unreachable!(),
            }
            if matches!(filter, "column-world" | "type" | "source") {
                assert_eq!(
                    runtime.state.feed_scroll_anchor_id.as_deref(),
                    Some("item-31")
                );
            } else if filter == "column-tech" {
                assert_eq!(
                    runtime.state.feed_scroll_anchor_id.as_deref(),
                    Some("item-30")
                );
            }
            for _ in 0..steps {
                runtime.frame(1.0 / 60.0);
            }
            let before = runtime
                .elements()
                .iter()
                .find(|e| e.key.as_deref() == Some("feed-rows"))
                .unwrap()
                .scrolled[1] as f64;
            let visible = crate::state::filtered_items_for_state(&runtime.state);
            let actual_id = visible[(before / FEED_ROW_HEIGHT) as usize].id.clone();
            assert!((before - runtime.state.feed_scroll_offset).abs() < 1.0);
            runtime.update(|state, _| {
                state
                    .feed_items
                    .splice(0..0, [article(100, "b"), article(101, "a")]);
                state.restore_feed_scroll_after_items_change();
            });
            frame(&mut runtime);
            let after = runtime
                .elements()
                .iter()
                .find(|e| e.key.as_deref() == Some("feed-rows"))
                .unwrap()
                .scrolled[1] as f64;
            let visible = crate::state::filtered_items_for_state(&runtime.state);
            let actual_after_id = &visible[(after / FEED_ROW_HEIGHT) as usize].id;
            assert_eq!(
                actual_after_id, &actual_id,
                "refresh moved the visible article after {steps} frames, {filter}"
            );
            assert!((before % FEED_ROW_HEIGHT - after % FEED_ROW_HEIGHT).abs() < 1.0);
        }
    }
}

#[test]
fn empty_scope_then_restore_and_scroll_uses_the_new_viewport() {
    let mut state = filtered_state(false);
    state.selected_source = "all".into();
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    frame(&mut runtime);
    runtime.update(|_, tx| {
        tx.scroll_to_instant("feed-items", 0.0, (30.0 * FEED_ROW_HEIGHT + 17.0) as f32)
    });
    frame(&mut runtime);
    runtime.update(|state, _| state.select_feed_column(FeedColumnFilter::Unknown));
    frame(&mut runtime);
    assert!(runtime.state.feed_scroll_anchor.is_none());
    assert!(runtime.state.feed_scroll_anchor_id.is_none());
    runtime.update(|state, _| state.select_feed_column(FeedColumnFilter::All));
    frame(&mut runtime);
    runtime.update(|_, tx| {
        tx.scroll_to_instant("feed-items", 0.0, (10.0 * FEED_ROW_HEIGHT + 17.0) as f32)
    });
    frame(&mut runtime);
    let actual = runtime
        .elements()
        .iter()
        .find(|e| e.key.as_deref() == Some("feed-rows"))
        .unwrap()
        .scrolled[1] as f64;
    assert_eq!(actual, runtime.state.feed_scroll_offset);
    assert_eq!(
        runtime.state.feed_scroll_anchor_id.as_deref(),
        Some("item-10")
    );
    runtime.update(|state, _| {
        state.feed_items.insert(0, article(101, "a"));
        state.restore_feed_scroll_after_items_change();
    });
    frame(&mut runtime);
    assert_eq!(
        runtime.state.feed_scroll_anchor_id.as_deref(),
        Some("item-10")
    );
}

#[test]
fn filtered_refresh_restores_visible_anchor_and_intra_row_offset() {
    for by_column in [false, true] {
        let mut runtime = Runtime::new(
            filtered_state(by_column),
            crate::ui::view,
            (1920.0, 1080.0),
            Env::new(true, 1.0),
        );
        frame(&mut runtime);
        runtime.update(|_, tx| {
            tx.scroll_to_instant("feed-items", 0.0, (15.0 * FEED_ROW_HEIGHT + 17.0) as f32)
        });
        frame(&mut runtime);
        runtime.focus_by_role("button", "Refresh local fixture");
        let focused = focused_key(&runtime).expect("refresh button has focus");
        assert_eq!(focused, "refresh");
        let anchor_id = runtime
            .state
            .feed_scroll_anchor_id
            .clone()
            .expect("scroll captures a visible article");
        let before_y = row_y(&runtime, &anchor_id).expect("anchor row is rendered");
        let intra = runtime
            .state
            .feed_scroll_anchor
            .expect("scroll anchor")
            .intra_row_offset;
        runtime.update(|state, _| {
            state
                .feed_items
                .splice(0..0, [article(100, "b"), article(101, "a")]);
            state.restore_feed_scroll_after_items_change();
        });
        assert_eq!(
            runtime.state.feed_scroll_anchor_id.as_deref(),
            Some(anchor_id.as_str())
        );
        let visible = crate::state::filtered_items_for_state(&runtime.state);
        assert_eq!(
            visible[runtime.state.feed_scroll_anchor.unwrap().row.index()].id,
            anchor_id
        );
        frame(&mut runtime);
        assert_eq!(focused_key(&runtime).as_deref(), Some(focused.as_str()));
        let after_y = row_y(&runtime, &anchor_id).expect("anchor remains rendered");
        assert!(
            (before_y - after_y).abs() < 1.0,
            "visible row moved from {before_y} to {after_y}"
        );
        assert_eq!(
            runtime.state.feed_scroll_anchor_id.as_deref(),
            Some(anchor_id.as_str())
        );
        assert!((runtime.state.feed_scroll_anchor.unwrap().intra_row_offset - intra).abs() < 1.0);

        // A second refresh must issue another viewport correction after the
        // first one has been consumed by the mounted view.
        let anchor = runtime.state.feed_scroll_anchor.unwrap();
        let visible = crate::state::filtered_items_for_state(&runtime.state);
        let next_id = visible[anchor.row.index() + 1].id.clone();
        runtime.update(|state, _| {
            state.feed_items.retain(|item| item.id != anchor_id);
            state.restore_feed_scroll_after_items_change();
        });
        frame(&mut runtime);
        assert_eq!(focused_key(&runtime).as_deref(), Some(focused.as_str()));
        let next_y = row_y(&runtime, &next_id).expect("replacement anchor is rendered");
        assert!((before_y - next_y).abs() < 1.0);
        assert_eq!(
            runtime.state.feed_scroll_anchor_id.as_deref(),
            Some(next_id.as_str())
        );
        assert!((runtime.state.feed_scroll_anchor.unwrap().intra_row_offset - intra).abs() < 1.0);
        assert!(runtime.state.feed_scroll_restore.is_none());
    }
}

#[test]
fn filtered_refresh_rebinds_deleted_anchor_to_visible_row() {
    for by_column in [false, true] {
        let mut runtime = Runtime::new(
            filtered_state(by_column),
            crate::ui::view,
            (1920.0, 1080.0),
            Env::new(true, 1.0),
        );
        frame(&mut runtime);
        runtime.update(|_, tx| {
            tx.scroll_to_instant("feed-items", 0.0, (15.0 * FEED_ROW_HEIGHT + 17.0) as f32)
        });
        frame(&mut runtime);
        let id = runtime
            .state
            .feed_scroll_anchor_id
            .clone()
            .expect("visible anchor");
        let old_anchor = runtime.state.feed_scroll_anchor.unwrap();
        let visible = crate::state::filtered_items_for_state(&runtime.state);
        let next_id = visible[old_anchor.row.index() + 1].id.clone();
        let anchor_y = row_y(&runtime, &id).expect("anchor row is rendered");
        runtime.update(|state, _| {
            state.feed_items.retain(|item| item.id != id);
            state.restore_feed_scroll_after_items_change();
        });
        let visible = crate::state::filtered_items_for_state(&runtime.state);
        let anchor = runtime.state.feed_scroll_anchor.expect("fallback anchor");
        assert_eq!(anchor.row.index(), old_anchor.row.index());
        let expected = &visible[anchor.row.index()].id;
        assert_eq!(runtime.state.feed_scroll_anchor_id.as_ref(), Some(expected));
        assert!((anchor.intra_row_offset - old_anchor.intra_row_offset).abs() < 1.0);
        frame(&mut runtime);
        let after_y = row_y(&runtime, &next_id).expect("next row remains rendered");
        assert!(
            (anchor_y - after_y).abs() < 1.0,
            "fallback row should occupy {anchor_y}, got {after_y}"
        );
        assert_eq!(
            runtime.state.feed_scroll_anchor_id.as_deref(),
            Some(next_id.as_str())
        );
    }
}
