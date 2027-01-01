//! Synthetic, already-loaded Feed snapshots for S3 tests and native measurement.
//! These snapshots bypass HTTP and must never be treated as single API responses.

use std::collections::BTreeSet;

use serde_json::Value;
use siftivra_api::RemoteNodeIdentity;
use siftivra_core::feed::FeedItem;

use crate::feed::source_catalog::{CatalogSource, SourceCatalog};
use crate::feed::{FeedStatus, normalize_published_at, safe_external_url};
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::State;
use crate::state::node_remote::NodeFeed;

const ENDPOINT: &str = "https://example.test";

pub(super) struct Fixture {
    pub(super) catalog: SourceCatalog,
    pub(super) items: Vec<FeedItem>,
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
    if !text.contains('T') {
        return Err(format!("invalid RFC3339 {name}"));
    }
    normalize_published_at(&Value::from(text)).ok_or_else(|| format!("invalid RFC3339 {name}"))
}

pub(super) fn parse_fixture(value: &Value) -> Result<Fixture, String> {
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

/// Use the same completed-snapshot application path as a normal desktop read.
pub(super) fn apply_fixture(fixture: Fixture) -> State {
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

#[cfg(feature = "native-perf")]
impl State {
    /// Load only an explicitly selected, bounded local snapshot before window startup.
    /// The feature is absent from normal builds. No HTTP request is made here.
    pub(crate) fn native_performance_state() -> Result<Option<Self>, String> {
        use std::io::Read;

        const MAX_BYTES: u64 = 4 * 1024 * 1024;
        let Some(path) = std::env::var_os("SIFTIVRA_S3_NATIVE_FIXTURE") else {
            return Ok(None);
        };
        let file = open_native_fixture(std::path::Path::new(&path))?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("fixture exceeds 4 MiB".into());
        }
        let value: Value = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        let fixture = parse_fixture(&value)?;
        validate_native_size(&fixture)?;
        let count = fixture.items.len();
        let start = std::time::Instant::now();
        let mut state = apply_fixture(fixture);
        state.status = FeedStatus::SyntheticLoaded;
        eprintln!(
            "S3 native loaded snapshot: sources=30 rows={count} apply={:?}",
            start.elapsed()
        );
        Ok(Some(state))
    }
}

#[cfg(feature = "native-perf")]
pub(super) fn open_native_fixture(path: &std::path::Path) -> Result<std::fs::File, String> {
    // Reject special files before opening them. In particular, opening a FIFO
    // for reading can otherwise wait indefinitely for a writer.
    let metadata = std::fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("fixture must be a regular file".into());
    }
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    if !file
        .metadata()
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("fixture must be a regular file".into());
    }
    Ok(file)
}

#[cfg(feature = "native-perf")]
pub(super) fn validate_native_size(fixture: &Fixture) -> Result<(), String> {
    if fixture.catalog.sources.len() != 30 || !matches!(fixture.items.len(), 3000 | 10000) {
        return Err("expected 30 sources and 3000 or 10000 articles".into());
    }
    for (index, source) in fixture.catalog.sources.iter().enumerate() {
        let expected = format!("source-{:02}", index + 1);
        let expected_count = (fixture.items.len() + 29 - index) / 30;
        let count = fixture
            .items
            .iter()
            .filter(|item| item.source_ids.contains(&expected))
            .count();
        if source.id != expected || count != expected_count {
            return Err(format!("unexpected source or article count for {expected}"));
        }
    }
    Ok(())
}
