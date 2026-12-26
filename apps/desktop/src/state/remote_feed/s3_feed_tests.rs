//! Local, post-normalization Feed snapshots for software performance probes.
//! These tests never start a transport or use the latest-items API limits.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use rune::{Env, Runtime};
use serde_json::Value;
use siftivra_core::feed::FeedItem;

use super::s3_fixture::{Fixture, apply_fixture, parse_fixture};
use crate::feed::ALL_SOURCES;
use crate::state::{State, filtered_items_for_state};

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

#[cfg(feature = "native-perf")]
#[test]
fn native_fixture_requires_the_full_s3_workload() {
    let fixture = parse_fixture(&small_fixture()).unwrap();
    assert!(super::s3_fixture::validate_native_size(&fixture).is_err());
}

#[cfg(feature = "native-perf")]
#[test]
fn native_fixture_accepts_only_regular_files() {
    let directory = std::env::temp_dir().join(format!("siftivra-s3-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let file = directory.join("fixture.json");
    std::fs::write(&file, "{}").unwrap();
    assert!(super::s3_fixture::open_native_fixture(&file).is_ok());
    assert!(super::s3_fixture::open_native_fixture(&directory).is_err());
    assert!(super::s3_fixture::open_native_fixture(&directory.join("missing")).is_err());
    #[cfg(unix)]
    {
        let link = directory.join("link");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        assert!(super::s3_fixture::open_native_fixture(&link).is_err());
        let fifo = directory.join("fifo");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(&fifo)
                .status()
                .unwrap()
                .success()
        );
        assert!(super::s3_fixture::open_native_fixture(&fifo).is_err());
        assert!(super::s3_fixture::open_native_fixture(Path::new("/dev/null")).is_err());
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[cfg(feature = "native-perf")]
#[test]
fn native_fixture_status_identifies_loaded_synthetic_data() {
    let mut state = apply_fixture(parse_fixture(&small_fixture()).unwrap());
    assert_eq!(state.status, crate::feed::FeedStatus::RemoteRefreshed);
    state.status = crate::feed::FeedStatus::SyntheticLoaded;
    assert_eq!(state.status.label(), "Synthetic loaded Feed");
}

#[test]
#[ignore = "requires SIFTIVRA_S3_FEED_FIXTURE pointing to a generated local JSON file"]
fn s3_synthetic_feed_external() {
    let path = std::env::var_os("SIFTIVRA_S3_FEED_FIXTURE").expect("set SIFTIVRA_S3_FEED_FIXTURE");
    let start = Instant::now();
    let value: Value = serde_json::from_reader(File::open(Path::new(&path)).expect("open fixture"))
        .expect("read fixture JSON");
    let fixture = parse_fixture(&value).expect("validate fixture");
    #[cfg(feature = "native-perf")]
    super::s3_fixture::validate_native_size(&fixture).expect("validate native workload");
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
