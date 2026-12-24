use rune::{Env, Key, KeyEvent, Mods, Runtime};
use siftivra_core::feed::FeedItem;

use super::feed_column::{FeedColumnFilter, FeedColumnIndex};
use crate::feed::source_catalog::{CatalogSource, SourceCatalog};

fn source(id: &str, column: Option<&str>) -> CatalogSource {
    CatalogSource {
        id: id.into(),
        name: id.into(),
        title: None,
        disabled: false,
        column: column.map(str::to_owned),
        column_name: None,
        source_type: "normal".into(),
    }
}

fn article(source: &str) -> FeedItem {
    FeedItem::new(
        format!("article-{source}"),
        "Article",
        format!("https://example.test/{source}"),
        "2026-12-20T00:00:00Z",
        source,
    )
}

fn item_column(item: &FeedItem, catalog: Option<&SourceCatalog>) -> FeedColumnFilter {
    FeedColumnIndex::new(catalog).item_column(item)
}

#[test]
fn column_uses_the_representative_and_distinguishes_missing_information() {
    let catalog = SourceCatalog {
        sources: vec![
            source("a", Some("tech")),
            source("z", Some("world")),
            source("plain", None),
        ],
        columns: vec![],
    };
    let mut item = article("z");
    item.source_ids.insert("a".into());
    assert_eq!(
        item_column(&item, Some(&catalog)),
        FeedColumnFilter::Column("world".into())
    );
    assert_eq!(
        item_column(&article("plain"), Some(&catalog)),
        FeedColumnFilter::Uncategorized
    );
    assert_eq!(
        item_column(&article("missing"), Some(&catalog)),
        FeedColumnFilter::Unknown
    );
    assert_eq!(item_column(&item, None), FeedColumnFilter::Unknown);
    item.representative_source_id = None;
    assert_eq!(
        item_column(&item, Some(&catalog)),
        FeedColumnFilter::Unknown
    );
}

#[test]
fn aliases_resolve_to_the_same_source_only_when_columns_agree() {
    let mut catalog = SourceCatalog {
        sources: vec![
            source("v2ex", Some("tech")),
            source("v2ex-share", Some("tech")),
        ],
        columns: vec![],
    };
    let mut item = article("v2ex");
    item.representative_source_id = Some("v2ex-share".into());
    assert_eq!(
        item_column(&item, Some(&catalog)),
        FeedColumnFilter::Column("tech".into())
    );
    catalog.sources[1].column = Some("world".into());
    assert_eq!(
        item_column(&item, Some(&catalog)),
        FeedColumnFilter::Unknown
    );
    catalog.sources[1].column = None;
    assert_eq!(
        item_column(&item, Some(&catalog)),
        FeedColumnFilter::Unknown
    );
}

#[test]
fn source_column_controls_classification_and_disabled_aliases_do_not_conflict() {
    let mut disabled = source("v2ex", Some("world"));
    disabled.disabled = true;
    let catalog = SourceCatalog {
        sources: vec![source("v2ex-share", Some("tech")), disabled],
        columns: vec![siftivra_contract::SourceMetadataColumn {
            id: "world".into(),
            name: "World".into(),
            source_ids: vec!["v2ex-share".into()],
        }],
    };
    assert_eq!(
        item_column(&article("v2ex-share"), Some(&catalog)),
        FeedColumnFilter::Column("tech".into())
    );
}

#[test]
fn blank_column_ids_are_unknown_and_never_offered_as_options() {
    let catalog = SourceCatalog {
        sources: vec![source("blank", Some("  ")), source("valid", Some("tech"))],
        columns: vec![siftivra_contract::SourceMetadataColumn {
            id: "  ".into(),
            name: "Blank".into(),
            source_ids: vec!["blank".into()],
        }],
    };
    assert_eq!(
        item_column(&article("blank"), Some(&catalog)),
        FeedColumnFilter::Unknown
    );
    let state = super::State {
        displayed_source_catalog: Some(catalog),
        ..super::State::default()
    };
    assert!(state.feed_column_options().iter().all(|(filter, label)| {
        !matches!(filter, FeedColumnFilter::Column(id) if id.trim().is_empty())
            && !label.trim().is_empty()
    }));
}

#[test]
fn selection_retention_uses_source_search_and_retained_source_fallback() {
    let mut state = super::State {
        feed_items: vec![article("a")],
        displayed_source_catalog: Some(SourceCatalog {
            sources: vec![source("a", Some("tech"))],
            columns: vec![],
        }),
        feed_column_filter: FeedColumnFilter::Column("tech".into()),
        selected_source: "other".into(),
        selected_item: Some("article-a".into()),
        retained_feed_source_fallback: true,
        ..super::State::default()
    };
    state.retain_visible_feed_selection();
    assert_eq!(state.selected_item.as_deref(), Some("article-a"));
    state.filter_text.text = "does not match".into();
    state.retain_visible_feed_selection();
    assert!(state.selected_item.is_none());
    state.filter_text.text.clear();
    state.selected_item = Some("article-a".into());
    state.retained_feed_source_fallback = false;
    state.retain_visible_feed_selection();
    assert!(state.selected_item.is_none());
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
fn column_controls_are_keyboard_accessible_and_filter_only_visible_rows() {
    let state = super::State {
        feed_items: vec![article("a"), article("z")],
        displayed_source_catalog: Some(SourceCatalog {
            sources: vec![source("a", Some("tech")), source("z", Some("world"))],
            columns: vec![],
        }),
        ..super::State::default()
    };
    let mut runtime = Runtime::new(state, crate::ui::view, (720.0, 475.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime.set_full_keyboard_access(false);
    tab_to(&mut runtime, "feed-column-toggle");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert!(runtime.state.feed_column_menu_open);
    tab_to(&mut runtime, "feed-column-id-world");
    runtime.key(KeyEvent {
        key: Key::Enter,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.feed_column_filter,
        FeedColumnFilter::Column("world".into())
    );
    assert_eq!(crate::ui::filtered_items_for_state(&runtime.state).len(), 1);
    assert!(!runtime.state.has_remote_work());
    assert!(!runtime.state.feed_column_menu_open);
    assert!(crate::ui::on_key(
        &mut runtime.state,
        &KeyEvent::from(Key::Down),
        &mut rune::Tx::default(),
    ));
    assert_eq!(runtime.state.selected_item.as_deref(), Some("article-z"));
}

fn column_runtime() -> Runtime<super::State> {
    let catalog = SourceCatalog {
        sources: vec![source("a", Some("tech")), source("z", Some("world"))],
        columns: vec![],
    };
    let state = super::State {
        feed_items: vec![article("a"), article("z")],
        source_options: catalog.options(),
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
    runtime
}

fn click(runtime: &mut Runtime<super::State>, key: &str) {
    runtime.frame(0.0);
    runtime.click(key);
    runtime.frame(0.0);
}

fn choose_column(runtime: &mut Runtime<super::State>, key: &str) {
    click(runtime, "feed-column-toggle");
    click(runtime, key);
}

#[test]
fn reselecting_a_column_clears_selection_hidden_by_source_or_search() {
    let mut runtime = column_runtime();
    choose_column(&mut runtime, "feed-column-id-tech");
    click(&mut runtime, "item-article-a");
    assert_eq!(runtime.state.selected_item.as_deref(), Some("article-a"));
    click(&mut runtime, "source-z");
    choose_column(&mut runtime, "feed-column-id-tech");
    assert!(runtime.state.selected_item.is_none());

    click(&mut runtime, "source-all");
    click(&mut runtime, "item-article-a");
    click(&mut runtime, "global-search");
    runtime.paste("missing");
    runtime.frame(0.0);
    choose_column(&mut runtime, "feed-column-all");
    assert!(runtime.state.selected_item.is_none());
}

#[test]
fn reselecting_a_column_keeps_a_visible_selection() {
    let mut runtime = column_runtime();
    choose_column(&mut runtime, "feed-column-id-tech");
    click(&mut runtime, "item-article-a");
    choose_column(&mut runtime, "feed-column-id-tech");
    assert_eq!(runtime.state.selected_item.as_deref(), Some("article-a"));
    choose_column(&mut runtime, "feed-column-all");
    assert_eq!(runtime.state.selected_item.as_deref(), Some("article-a"));
}
