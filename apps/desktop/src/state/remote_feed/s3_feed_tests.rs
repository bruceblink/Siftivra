//! Local, post-normalization Feed snapshots for software performance probes.
//! These tests never start a transport or use the latest-items API limits.

use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use rune::{Env, Runtime};
use serde_json::Value;
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;

use crate::feed::source_catalog::{CatalogSource, SourceCatalog};
use crate::feed::{ALL_SOURCES, FeedStatus, safe_external_url};
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::node_remote::NodeFeed;
use crate::state::{State, filtered_items_for_state};

const ENDPOINT: &str = "https://example.test";

struct Fixture {
    catalog: SourceCatalog,
    items: Vec<FeedItem>,
}

fn field<'a>(value: &'a Value, name: &str) -> Result<&'a str, String> {
    value
        .get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && s.trim() == *s)
        .ok_or_else(|| format!("missing or invalid {name}"))
}

fn timestamp(value: &Value, name: &str) -> Result<String, String> {
    let text = field(value, name)?;
    if !text.contains('T')
        || siftivra_contract::normalize_history_since(&Value::from(text)).is_none()
    {
        return Err(format!("invalid RFC3339 {name}"));
    }
    Ok(text.to_owned())
}

fn parse_fixture(value: &Value) -> Result<Fixture, String> {
    if value.get("version").and_then(Value::as_u64) != Some(1) {
        return Err("unsupported fixture version".into());
    }
    timestamp(value, "generated_at")?;
    let sources = value
        .get("sources")
        .and_then(Value::as_array)
        .ok_or("missing sources")?;
    let articles = value
        .get("articles")
        .and_then(Value::as_array)
        .ok_or("missing articles")?;
    let mut source_ids = BTreeSet::new();
    let mut catalog = SourceCatalog {
        sources: Vec::with_capacity(sources.len()),
        columns: vec![],
    };
    for source in sources {
        let id = field(source, "id")?;
        if !source_ids.insert(id.to_owned()) {
            return Err(format!("duplicate source {id}"));
        }
        catalog.sources.push(CatalogSource {
            id: id.to_owned(),
            name: field(source, "name")?.to_owned(),
            title: None,
            disabled: false,
            column: None,
            column_name: None,
            source_type: "synthetic".into(),
        });
    }
    let mut ids = BTreeSet::new();
    let mut urls = BTreeSet::new();
    let mut items = Vec::with_capacity(articles.len());
    for article in articles {
        let id = field(article, "id")?;
        let source = field(article, "source_id")?;
        let url = field(article, "url")?;
        if !source_ids.contains(source)
            || !ids.insert(id.to_owned())
            || !urls.insert(url.to_owned())
        {
            return Err(format!("unknown source or duplicate article {id}"));
        }
        if !url.starts_with("https://example.test/") || safe_external_url(url).is_none() {
            return Err(format!("non-synthetic article URL for {id}"));
        }
        items.push(FeedItem::new(
            id,
            field(article, "title")?,
            url,
            timestamp(article, "published_at")?,
            source,
        ));
    }
    if catalog.sources.is_empty() || items.is_empty() {
        return Err("empty fixture".into());
    }
    Ok(Fixture { catalog, items })
}

/// Enter the same completed-snapshot application path used by the desktop.
/// The synthetic NodeFeed is constructed in memory and never requests an endpoint.
fn apply_fixture(fixture: Fixture) -> State {
    let mut state = State::default();
    state.remote_base_url.text = ENDPOINT.into();
    let node = RemoteNodeIdentity::new(ENDPOINT, "s3-synthetic").unwrap();
    let source = state.selected_source.clone();
    let range = state.feed_time_range;
    state.apply_node_feed(
        ENDPOINT.into(),
        source,
        range,
        Ok(NodeFeed {
            node,
            catalog: Some(fixture.catalog),
            result: RemoteFeedResult::Complete(fixture.items),
        }),
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    state
}

fn check_render(
    state: State,
    expected_count: usize,
    expected_first: &FeedItem,
) -> (Runtime<State>, Duration) {
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    let start = Instant::now();
    runtime.frame(0.0);
    let frame_time = start.elapsed();
    let elements = runtime.elements();
    let mounted = elements
        .iter()
        .filter(|e| e.role == "article" && !e.exiting)
        .count();
    assert!(mounted > 0, "no mounted articles");
    if expected_count >= 30 {
        assert!(
            mounted < expected_count,
            "mounted {mounted} of {expected_count}"
        );
    }
    let key = format!("item-{}", expected_first.id);
    let row = elements
        .iter()
        .find(|e| e.key.as_deref() == Some(&key) && e.role == "article")
        .unwrap_or_else(|| panic!("missing mounted row {key}"));
    assert!(row.label.as_deref().is_some_and(|label| {
        label.contains(&expected_first.title)
            && expected_first
                .source_ids
                .iter()
                .all(|source| label.contains(source))
    }));
    let visible = format!("{expected_count} visible");
    assert!(elements.iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|text| text.starts_with(&visible))
    }));
    eprintln!("Rune software Feed: visible={expected_count} mounted_articles={mounted}");
    (runtime, frame_time)
}

fn exercise(fixture: Fixture) {
    let count = fixture.items.len();
    let first = fixture.items[0].clone();
    let source = first.representative_source_id.clone().unwrap();
    let source_count = fixture
        .items
        .iter()
        .filter(|item| item.source_ids.contains(&source))
        .count();
    let source_name = fixture
        .catalog
        .options()
        .into_iter()
        .find(|option| option.id == source)
        .unwrap()
        .name;
    let start = Instant::now();
    let state = apply_fixture(fixture);
    let apply_time = start.elapsed();
    assert_eq!(
        state.source_options.len(),
        state
            .displayed_source_catalog
            .as_ref()
            .unwrap()
            .sources
            .len()
    );
    assert!(
        state
            .source_options
            .iter()
            .any(|option| option.id == source && option.name == source_name)
    );
    assert_eq!(filtered_items_for_state(&state).len(), count);
    let (mut runtime, render_time) = check_render(state, count, &first);
    runtime.update(|state, _| state.select_source(&source));
    assert_eq!(filtered_items_for_state(&runtime.state).len(), source_count);
    assert_ne!(source, ALL_SOURCES);
    runtime.frame(0.0);
    let elements = runtime.elements();
    let visible = format!("{source_count} visible");
    assert!(elements.iter().any(|e| {
        e.text
            .as_deref()
            .is_some_and(|text| text.starts_with(&visible))
    }));
    assert!(
        elements
            .iter()
            .any(|e| e.key.as_deref() == Some(&format!("item-{}", first.id))
                && e.role == "article"
                && !e.exiting)
    );
    let filtered_mounted = elements
        .iter()
        .filter(|e| e.role == "article" && !e.exiting)
        .count();
    assert!(filtered_mounted > 0 && filtered_mounted < source_count);
    eprintln!(
        "S3 software-only: total={count} source={source} filtered={source_count} mounted_filtered={filtered_mounted} apply={apply_time:?} first_frame={render_time:?}"
    );
}

fn small_fixture() -> Value {
    serde_json::json!({
        "version": 1, "generated_at": "2026-12-20T12:00:00Z",
        "sources": [{"id":"source-01","name":"Synthetic source 01"}, {"id":"source-02","name":"Synthetic source 02"}],
        "articles": [
            {"id":"a1","source_id":"source-01","title":"Synthetic article 000001","url":"https://example.test/articles/1","published_at":"2026-12-20T12:00:00Z"},
            {"id":"a2","source_id":"source-02","title":"Synthetic article 000002","url":"https://example.test/articles/2","published_at":"2026-12-20T11:59:59Z"},
            {"id":"a3","source_id":"source-01","title":"Synthetic article 000003","url":"https://example.test/articles/3","published_at":"2026-12-20T11:59:58Z"}
        ]
    })
}

#[test]
fn s3_synthetic_feed_small() {
    let value = small_fixture();
    // The small case checks the same application and row rendering path.
    let fixture = parse_fixture(&value).unwrap();
    let first = fixture.items[0].clone();
    let state = apply_fixture(fixture);
    assert_eq!(filtered_items_for_state(&state).len(), 3);
    check_render(state, 3, &first);
}

#[test]
fn s3_synthetic_feed_rejects_invalid_local_data() {
    for (field, value) in [
        ("source_id", "missing"),
        ("id", "a2"),
        ("url", "https://other.test/article"),
        ("published_at", "invalid"),
    ] {
        let mut fixture = small_fixture();
        fixture["articles"][0][field] = Value::from(value);
        assert!(parse_fixture(&fixture).is_err(), "accepted invalid {field}");
    }
}

#[test]
#[ignore = "requires SIFTIVRA_S3_FEED_FIXTURE pointing to a generated local JSON file"]
fn s3_synthetic_feed_external() {
    let path = std::env::var_os("SIFTIVRA_S3_FEED_FIXTURE").expect("set SIFTIVRA_S3_FEED_FIXTURE");
    let start = Instant::now();
    let value: Value = serde_json::from_reader(File::open(Path::new(&path)).expect("open fixture"))
        .expect("read fixture JSON");
    let fixture = parse_fixture(&value).expect("validate fixture");
    assert_eq!(fixture.catalog.sources.len(), 30);
    assert!(matches!(fixture.items.len(), 3000 | 10000));
    let count = fixture.items.len();
    assert_eq!(
        fixture
            .items
            .iter()
            .filter(|item| item.source_ids.contains("source-01"))
            .count(),
        count.div_ceil(30)
    );
    assert_eq!(
        fixture.items.last().unwrap().title,
        format!("Synthetic article {count:06}")
    );
    assert_eq!(fixture.items[0].title, "Synthetic article 000001");
    assert_eq!(
        fixture.items[0].source_ids.first().map(String::as_str),
        Some("source-01")
    );
    eprintln!("S3 fixture read and validation: {:?}", start.elapsed());
    exercise(fixture);
}
