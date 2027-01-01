use rune::{Env, Key, KeyEvent, Mods, Runtime};
use siftivra_core::feed::FeedItem;

use super::{FeedTypeFilter, FeedTypeIndex};
use crate::feed::source_catalog::{CatalogSource, SourceCatalog};

fn source(id: &str, source_type: &str, disabled: bool) -> CatalogSource {
    CatalogSource {
        id: id.into(),
        name: id.into(),
        title: None,
        disabled,
        column: None,
        column_name: None,
        source_type: source_type.into(),
    }
}

fn item(source: &str) -> FeedItem {
    FeedItem::new(
        format!("article-{source}"),
        "Article",
        format!("https://example.test/{source}"),
        "2026-12-20T00:00:00Z",
        source,
    )
}

#[test]
fn type_uses_representative_and_distinguishes_unknown() {
    let catalog = SourceCatalog {
        sources: vec![
            source("a", "normal", false),
            source("z", "hottest", false),
            source("r", "realtime", false),
            source("bad", "future", false),
        ],
        columns: vec![],
    };
    let index = FeedTypeIndex::new(Some(&catalog));
    let mut shared = item("z");
    shared.source_ids.insert("a".into());
    assert_eq!(index.item_type(&shared), FeedTypeFilter::Hottest);
    assert_eq!(index.item_type(&item("a")), FeedTypeFilter::Normal);
    assert_eq!(index.item_type(&item("r")), FeedTypeFilter::Realtime);
    assert_eq!(index.item_type(&item("bad")), FeedTypeFilter::Unknown);
    assert_eq!(index.item_type(&item("missing")), FeedTypeFilter::Unknown);
    assert_eq!(
        FeedTypeIndex::new(None).item_type(&shared),
        FeedTypeFilter::Unknown
    );
    shared.representative_source_id = None;
    assert_eq!(index.item_type(&shared), FeedTypeFilter::Unknown);
}

#[test]
fn aliases_must_agree_and_disabled_sources_do_not_conflict() {
    let mut catalog = SourceCatalog {
        sources: vec![
            source("v2ex", "normal", false),
            source("v2ex-share", "normal", false),
        ],
        columns: vec![],
    };
    let article = item("v2ex-share");
    assert_eq!(
        FeedTypeIndex::new(Some(&catalog)).item_type(&article),
        FeedTypeFilter::Normal
    );
    catalog.sources[1].source_type = "hottest".into();
    assert_eq!(
        FeedTypeIndex::new(Some(&catalog)).item_type(&article),
        FeedTypeFilter::Unknown
    );
    catalog.sources[1].disabled = true;
    assert_eq!(
        FeedTypeIndex::new(Some(&catalog)).item_type(&article),
        FeedTypeFilter::Normal
    );
}

fn tab_to(runtime: &mut Runtime<super::State>, key: &str) {
    for _ in 0..160 {
        runtime.key(KeyEvent {
            key: Key::Tab,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        if runtime
            .elements()
            .iter()
            .any(|element| element.focused && element.key.as_deref() == Some(key))
        {
            return;
        }
    }
    panic!("Tab did not reach {key}");
}

#[test]
fn type_controls_are_keyboard_accessible_and_clear_hidden_selection() {
    let catalog = SourceCatalog {
        sources: vec![source("a", "normal", false), source("z", "hottest", false)],
        columns: vec![],
    };
    let state = super::State {
        feed_items: vec![item("a"), item("z")],
        selected_item: Some("article-a".into()),
        displayed_source_catalog: Some(catalog),
        ..super::State::default()
    };
    let mut runtime = Runtime::new(state, crate::ui::view, (720.0, 475.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.set_full_keyboard_access(false);
    tab_to(&mut runtime, "feed-type-toggle");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert!(runtime.state.feed_type_menu_open);
    tab_to(&mut runtime, "feed-type-hottest");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(runtime.state.feed_type_filter, FeedTypeFilter::Hottest);
    assert!(runtime.state.selected_item.is_none());
    assert!(!runtime.state.feed_type_menu_open);
    assert!(!runtime.state.has_remote_work());
    assert_eq!(crate::ui::filtered_items_for_state(&runtime.state).len(), 1);
    assert!(crate::ui::on_key(
        &mut runtime.state,
        &KeyEvent::from(Key::Down),
        &mut rune::Tx::default(),
    ));
    assert_eq!(runtime.state.selected_item.as_deref(), Some("article-z"));
}

#[test]
fn refreshing_local_samples_resets_the_source_type() {
    let catalog = SourceCatalog {
        sources: vec![source("z", "hottest", false)],
        columns: vec![],
    };
    let state = super::State {
        feed_items: vec![item("z")],
        displayed_source_catalog: Some(catalog),
        ..super::State::default()
    };
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("feed-type-toggle");
    runtime.frame(0.0);
    runtime.click("feed-type-hottest");
    runtime.frame(0.0);
    assert_eq!(runtime.state.feed_type_filter, FeedTypeFilter::Hottest);
    assert_eq!(crate::ui::filtered_items_for_state(&runtime.state).len(), 1);
    runtime.click("refresh");
    runtime.frame(0.0);
    assert_eq!(runtime.state.status, crate::feed::FeedStatus::Refreshed);
    assert_eq!(runtime.state.feed_type_filter, FeedTypeFilter::All);
    assert!(!crate::ui::filtered_items_for_state(&runtime.state).is_empty());
}

#[test]
fn filter_controls_share_the_available_row_at_supported_widths() {
    for (size, feed_width) in [
        ((960.0, 640.0), None),
        ((1200.0, 820.0), None),
        ((1280.0, 820.0), None),
        ((1920.0, 1080.0), None),
        ((1600.0, 900.0), Some(320.0)),
        ((1600.0, 900.0), Some(600.0)),
    ] {
        let mut state = super::State::default();
        state.panel_widths.feed = feed_width;
        let mut runtime = Runtime::new(state, crate::ui::view, size, Env::new(true, 1.0));
        runtime.frame(0.0);
        let elements = runtime.elements();
        let rect = |key: &str| {
            elements
                .iter()
                .find(|element| element.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("missing {key}"))
                .rect
        };
        let column = rect("feed-column-toggle");
        let source_type = rect("feed-type-toggle");
        let toolbar = rect("feed-filters-toolbar");
        let time_toolbar = rect("feed-time-toolbar");
        assert!(column[2] > 0.0 && source_type[2] > 0.0);
        assert!((column[1] - source_type[1]).abs() <= 1.0);
        assert!((column[2] - source_type[2]).abs() <= 1.0);
        assert!(
            (source_type[0]
                - column[0]
                - column[2]
                - crate::design_system::typography::CONTROL_GAP)
                .abs()
                <= 1.0
        );
        assert!((column[0] - toolbar[0]).abs() <= 1.0);
        assert!((source_type[0] + source_type[2] - toolbar[0] - toolbar[2]).abs() <= 1.0);
        assert!((toolbar[0] - time_toolbar[0]).abs() <= 1.0);
        assert!((toolbar[2] - time_toolbar[2]).abs() <= 1.0);
        runtime.click("feed-column-toggle");
        runtime.frame(0.0);
        assert!(runtime.state.feed_column_menu_open);
        runtime.click("feed-type-toggle");
        runtime.frame(0.0);
        assert!(runtime.state.feed_type_menu_open && !runtime.state.feed_column_menu_open);
        runtime.click("feed-type-hottest");
        runtime.frame(0.0);
        assert_eq!(runtime.state.feed_type_filter, FeedTypeFilter::Hottest);
        assert!(!runtime.state.has_remote_work());
    }
}

#[test]
fn opening_one_filter_menu_closes_the_other() {
    let mut runtime = Runtime::new(
        super::State::default(),
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("feed-column-toggle");
    runtime.frame(0.0);
    assert!(runtime.state.feed_column_menu_open);
    runtime.click("feed-type-toggle");
    runtime.frame(0.0);
    assert!(!runtime.state.feed_column_menu_open);
    assert!(runtime.state.feed_type_menu_open);
    runtime.click("feed-column-toggle");
    runtime.frame(0.0);
    assert!(runtime.state.feed_column_menu_open);
    assert!(!runtime.state.feed_type_menu_open);
}

#[test]
fn escape_closes_each_filter_menu_before_clearing_article_selection() {
    for menu in ["feed-column-toggle", "feed-type-toggle"] {
        let state = super::State {
            feed_items: vec![item("a")],
            selected_item: Some("article-a".into()),
            ..super::State::default()
        };
        let mut runtime = Runtime::new(
            state,
            crate::ui::view,
            (1920.0, 1080.0),
            Env::new(true, 1.0),
        );
        runtime.on_key = Some(crate::ui::on_key);
        runtime.frame(0.0);
        runtime.click(menu);
        runtime.frame(0.0);
        assert!(runtime.state.feed_column_menu_open || runtime.state.feed_type_menu_open);
        runtime.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        assert!(!runtime.state.feed_column_menu_open && !runtime.state.feed_type_menu_open);
        assert_eq!(runtime.state.selected_item.as_deref(), Some("article-a"));
        runtime.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
        assert!(runtime.state.selected_item.is_none());
    }
}
