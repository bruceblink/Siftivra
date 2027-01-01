use super::{reading_status_label, source_names};
use crate::design_system::{Appearance, ThemeTokens};
use crate::feed::safe_external_url;
use crate::state::{FEED_ROW_HEIGHT, State};
use rune::{Cx, Env, Runtime};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

fn view_row(state: &State, cx: &mut Cx<State>) -> rune::El {
    super::feed_item_row(
        &state.feed_items[0],
        state.selected_item.as_deref(),
        state,
        ThemeTokens::for_mode(state.appearance),
        cx.window_width(),
    )
}

fn article(id: &str) -> FeedItem {
    FeedItem::new(
        id,
        "Designing resilient systems",
        "https://example.test/articles/resilient",
        "2026-12-23T10:00:00Z",
        "engineering",
    )
}

fn article_row_label(item: &FeedItem, status: ReadingStatus, selected: bool) -> String {
    let published = crate::display_time::published(&item.published_at);
    super::article_row_label(item, status, selected, &published)
}

#[test]
fn row_label_contains_stable_article_metadata_and_selection_state() {
    let item = article("article-42");
    let time = crate::display_time::published(&item.published_at);

    assert_eq!(
        article_row_label(&item, ReadingStatus::Unread, false),
        format!(
            "Article Designing resilient systems · Source: engineering · Time: {time} · Status: Unread"
        )
    );
    assert_eq!(
        article_row_label(&item, ReadingStatus::Saved, true),
        format!(
            "Selected article Designing resilient systems · Source: engineering · Time: {time} · Status: Saved"
        )
    );
}

#[test]
fn row_source_and_status_labels_are_deterministic_for_multiple_sources() {
    let mut item = article("article-43");
    item.source_ids.insert("rust-blog".to_owned());

    assert_eq!(source_names(&item), "engineering, rust-blog");
    assert_eq!(reading_status_label(ReadingStatus::Hidden), "Hidden");
}

#[test]
fn mixed_language_and_emoji_are_preserved_in_the_article_label() {
    let item = FeedItem::with_sources(
        "article-unicode",
        "系统设计：Rust の未来 🚀 — resilient systems",
        "https://example.test/articles/unicode",
        "2026-12-23T10:00:00+08:00",
        ["研究", "engineering"],
    );

    let label = article_row_label(&item, ReadingStatus::Read, true);

    let time = crate::display_time::published(&item.published_at);
    for fragment in [
        "Selected article",
        "系统设计：Rust の未来 🚀 — resilient systems",
        "engineering",
        "研究",
        time.as_str(),
        "Status: Read",
    ] {
        assert!(
            label.contains(fragment),
            "missing {fragment:?} in {label:?}"
        );
    }
}

#[test]
fn long_title_source_and_url_remain_complete_at_the_ui_boundary() {
    let title = format!("{} 长标题 🚀", "A".repeat(180));
    let source = format!("source-{}-研究", "x".repeat(80));
    let url = format!("https://example.test/articles/{}", "segment/".repeat(100));
    let item = FeedItem::new(
        "article-long-text",
        title.as_str(),
        url.as_str(),
        "2026-12-23T10:00:00Z",
        source.as_str(),
    );

    let label = article_row_label(&item, ReadingStatus::Hidden, false);

    assert!(label.contains(title.as_str()));
    assert!(label.contains(source.as_str()));
    assert!(label.ends_with("Status: Hidden"));
    assert!(!label.contains('…'));
    assert_eq!(safe_external_url(url.as_str()), Some(url.as_str()));
}

#[test]
fn rendered_row_distinguishes_title_from_real_metadata_in_both_themes() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        for selected in [false, true] {
            let item = article("article-hierarchy");
            let state = State {
                appearance,
                selected_item: selected.then(|| item.id.clone()),
                feed_items: vec![item],
                ..State::default()
            };
            let mut runtime = Runtime::new(state, view_row, (420.0, 180.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = runtime.elements();
            let title = elements
                .iter()
                .find(|element| element.text.as_deref() == Some("Designing resilient systems"))
                .expect("article title is rendered");
            let metadata = elements
                .iter()
                .find(|element| {
                    element.key.as_deref() == Some("item-meta-source-article-hierarchy")
                })
                .expect("source, time and status are rendered");
            let theme = ThemeTokens::for_mode(appearance);
            assert!(title.rect[1] < metadata.rect[1]);
            assert!(
                title.text_style.as_ref().unwrap().size
                    > metadata.text_style.as_ref().unwrap().size
            );
            assert!(
                title.text_style.as_ref().unwrap().weight
                    > metadata.text_style.as_ref().unwrap().weight
            );
            assert_eq!(title.text_color, Some(theme.text));
            assert_eq!(metadata.text_color, Some(theme.text_secondary));
            let row = elements
                .iter()
                .find(|element| element.key.as_deref() == Some("item-article-hierarchy"))
                .expect("article row is rendered");
            assert!((row.rect[3] - FEED_ROW_HEIGHT as f32).abs() < 1.0);
            assert_eq!(row.border_color, Some(theme.separator));
            assert!(
                (title.rect[0]
                    - row.rect[0]
                    - crate::ui_kit::SELECTION_RAIL
                    - crate::ui_kit::CONTENT_INSET)
                    .abs()
                    < 1.0
            );
            assert!((metadata.rect[0] - title.rect[0]).abs() < 1.0);
            assert!(
                !elements.iter().any(|element| {
                    element.text.as_deref() == Some("Engineering and reliability")
                })
            );
            assert_eq!(
                elements.iter().any(|element| element.key.as_deref() == Some("reading-save-article-hierarchy")),
                selected
            );
        }
    }
}

#[test]
fn long_titles_do_not_cover_metadata_or_save_at_narrow_widths() {
    for width in [180.0, 260.0, 420.0] {
        let mut item = article("long-title");
        item.title = "A long multilingual title 系统设计 🚀 ".repeat(12);
        let title = item.title.clone();
        let state = State {
            selected_item: Some(item.id.clone()),
            feed_items: vec![item],
            ..State::default()
        };
        let mut runtime = Runtime::new(state, view_row, (width, 180.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let elements = runtime.elements();
        let title = elements
            .iter()
            .find(|element| element.text.as_deref() == Some(title.as_str()))
            .expect("title is present");
        let metadata = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("item-meta-source-long-title"))
            .expect("metadata is present");
        let save = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("reading-save-long-title"))
            .expect("save control is present");
        let row = elements
            .iter()
            .find(|element| element.key.as_deref() == Some("item-long-title"))
            .expect("row is present");
        assert!(title.truncate);
        assert!(title.rect[1] + title.rect[3] <= metadata.rect[1] + 1.0);
        assert!(metadata.rect[0] + metadata.rect[2] <= save.rect[0] + 1.0 || width == 180.0);
        assert!(save.rect[1] + save.rect[3] <= row.rect[1] + row.rect[3] + 1.0);
    }
}

#[test]
fn selection_rail_stops_before_the_row_divider() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        for selected in [false, true] {
            let item = article("divider");
            let state = State {
                appearance,
                selected_item: selected.then(|| item.id.clone()),
                feed_items: vec![item],
                ..State::default()
            };
            let mut runtime = Runtime::new(state, view_row, (320.0, 180.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = runtime.elements();
            let row = elements
                .iter()
                .find(|e| e.key.as_deref() == Some("item-divider"))
                .unwrap();
            let rail = elements
                .iter()
                .find(|e| {
                    (e.rect[2] - crate::ui_kit::SELECTION_RAIL).abs() < 0.1
                        && e.rect[3] > FEED_ROW_HEIGHT as f32 - 2.0
                })
                .expect("selection rail is reserved");
            let theme = ThemeTokens::for_mode(appearance);
            assert_eq!(row.border_color, Some(theme.separator));
            assert_eq!(rail.fill, if selected { theme.focus } else { theme.bg });
            let divider_top = row.rect[1] + row.rect[3] - 1.0;
            assert!((rail.rect[1] + rail.rect[3] - divider_top).abs() < 0.1);
        }
    }
}

#[test]
fn row_alignment_and_local_time_are_consistent_for_save_states() {
    let time = crate::display_time::published("2026-12-20T02:45:00Z");
    for appearance in [Appearance::Light, Appearance::Dark] {
        for selected in [false, true] {
            for saved in [false, true] {
                let mut item = article("spacing");
                item.published_at = "2026-12-20T02:45:00Z".to_owned();
                item.title = "A long synthetic title 系统设计 🚀 ".repeat(12);
                let mut state = State {
                    appearance,
                    selected_item: selected.then(|| item.id.clone()),
                    feed_items: vec![item.clone()],
                    ..State::default()
                };
                if saved {
                    state.set_article_reading_status(&item, ReadingStatus::Saved);
                }
                let mut runtime =
                    Runtime::new(state, view_row, (320.0, 180.0), Env::new(true, 1.0));
                runtime.frame(0.0);
                let elements = runtime.elements();
                let rect = |key: &str| {
                    elements
                        .iter()
                        .find(|e| e.key.as_deref() == Some(key))
                        .unwrap()
                        .rect
                };
                let row = rect("item-spacing");
                let title = rect("item-title-spacing");
                let source = rect("item-meta-source-spacing");
                let status = rect("item-meta-status-spacing");
                let inset = crate::ui_kit::CONTENT_INSET;
                assert!((title[0] - row[0] - crate::ui_kit::SELECTION_RAIL - inset).abs() < 0.1);
                assert!((source[0] - title[0]).abs() < 0.1);
                assert!(title[1] + title[3] <= source[1] + 1.0);
                assert!(source[0] + source[2] <= status[0] + 1.0);
                assert!(status[0] + status[2] <= row[0] + row[2] - inset + 1.0);
                if selected {
                    let save = rect("reading-save-spacing");
                    assert!(status[0] + status[2] <= save[0] + 1.0);
                    assert!((row[0] + row[2] - save[0] - save[2] - inset).abs() < 0.1);
                }
                let source = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("item-meta-source-spacing"))
                    .unwrap();
                assert_eq!(source.text.as_deref(), Some("engineering"));
                assert_eq!(
                    source.help.as_deref(),
                    Some(format!("engineering · {time}").as_str())
                );
                let row_element = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("item-spacing"))
                    .unwrap();
                assert!(
                    row_element
                        .accessible_name
                        .as_deref()
                        .is_some_and(|name| name.contains(&time))
                );
                assert_eq!(
                    runtime.state.feed_items[0].published_at,
                    "2026-12-20T02:45:00Z"
                );
            }
        }
    }
}

#[test]
fn narrow_rows_keep_the_entire_time_with_long_sources() {
    let expected_time = crate::display_time::published("2026-12-20T02:45:00Z");
    for width in [180.0, 256.0, 320.0, 480.0, 720.0] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            for selected in [false, true] {
                let mut item = article("long-source");
                item.published_at = "2026-12-20T02:45:00Z".to_owned();
                item.source_ids.insert("Very long source name ".repeat(12));
                let state = State {
                    appearance,
                    selected_item: selected.then(|| item.id.clone()),
                    feed_items: vec![item],
                    ..State::default()
                };
                let mut runtime =
                    Runtime::new(state, view_row, (width, 180.0), Env::new(true, 1.0));
                runtime.frame(0.0);
                let elements = runtime.elements();
                let time = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("item-meta-time-long-source"))
                    .expect("time has its own untruncated text");
                assert_eq!(time.text.as_deref(), Some(expected_time.as_str()));
                assert!(!time.text_cut, "time cut at width {width}");
                assert!(time.rect[0] >= 0.0 && time.rect[0] + time.rect[2] <= width + 0.1);
                let source = elements
                    .iter()
                    .find(|e| e.key.as_deref() == Some("item-meta-source-long-source"))
                    .unwrap();
                assert!(source.help.as_deref().unwrap().contains(&expected_time));
                if selected {
                    let save = elements
                        .iter()
                        .find(|e| e.key.as_deref() == Some("reading-save-long-source"))
                        .unwrap();
                    assert!(
                        time.rect[0] + time.rect[2] <= save.rect[0] + 0.1
                            || time.rect[1] + time.rect[3] <= save.rect[1] + 0.1
                            || save.rect[1] + save.rect[3] <= time.rect[1] + 0.1
                    );
                }
            }
        }
    }
}

#[test]
fn selection_does_not_move_source_or_time_vertically() {
    for width in [180.0, 256.0, 320.0, 420.0, 720.0] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let mut positions = Vec::new();
            for selected in [false, true] {
                let item = article("position");
                let state = State {
                    appearance,
                    selected_item: selected.then(|| item.id.clone()),
                    feed_items: vec![item],
                    ..State::default()
                };
                let mut runtime =
                    Runtime::new(state, view_row, (width, 180.0), Env::new(true, 1.0));
                runtime.frame(0.0);
                let elements = runtime.elements();
                let y = |key: &str| {
                    elements
                        .iter()
                        .find(|e| e.key.as_deref() == Some(key))
                        .unwrap()
                        .rect[1]
                };
                positions.push((y("item-meta-source-position"), y("item-meta-time-position")));
            }
            assert!(
                (positions[0].0 - positions[1].0).abs() < 0.1,
                "source moved at {width}: {positions:?}"
            );
            assert!(
                (positions[0].1 - positions[1].1).abs() < 0.1,
                "time moved at {width}: {positions:?}"
            );
        }
    }
}
