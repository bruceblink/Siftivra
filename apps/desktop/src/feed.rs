use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use siftivra_api::{
    ArticleSearchRequest, HttpRequest, HttpTransport, RequestId, UreqTransport, decode_sources,
};
use siftivra_contract::{MAX_ARTICLE_MILLISECONDS, SourceResponse, normalize_history_since};
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use time::{OffsetDateTime, UtcOffset, format_description::well_known::Rfc3339};

mod history_search;
mod remote;
pub mod source_catalog;

pub(crate) use source_catalog::SourceCatalog;
#[cfg(test)]
mod representative_tests;

pub(crate) use history_search::{
    history_request, history_result_from_payload, load_remote_history_snapshot_with_transport,
};
#[cfg(test)]
pub(crate) use history_search::{load_remote_history, load_remote_history_snapshot};
pub use remote::load_remote_items;
pub(crate) use remote::load_remote_items_for_sources_since_with_transport;

pub(crate) const ALL_SOURCES: &str = "all";
pub(crate) const DEFAULT_REMOTE_BASE_URL: &str = "https://news.likanug.top";
pub(crate) const REMOTE_BASE_URL_ENV: &str = "SIFTIVRA_REMOTE_BASE_URL";
pub(crate) const HISTORY_QUERY_ENV: &str = "SIFTIVRA_HISTORY_QUERY";
pub(crate) const DEFAULT_HISTORY_QUERY: &str = "rust";
pub(crate) const DEFAULT_REMOTE_SOURCE_ID: &str = "hackernews";
pub(crate) const REMOTE_FEED_REQUEST_ID: RequestId = RequestId::new(1);
pub(crate) const REMOTE_SOURCES_REQUEST_ID: RequestId = RequestId::new(2);
pub(crate) const REMOTE_HISTORY_EVENT_REQUEST_ID: RequestId = RequestId::new(4);

pub(crate) struct HistorySearchResult {
    pub(crate) items: Vec<FeedItem>,
    pub(crate) search_mode: Option<siftivra_contract::ArticleSearchMode>,
    pub(crate) event_ids: BTreeMap<String, String>,
    pub(crate) snapshot: Option<HistorySnapshotWrite>,
    pub(crate) dropped_rows: usize,
}

pub(crate) struct HistorySnapshotWrite {
    pub(crate) location: crate::history_persistence::HistoryCacheLocation,
    pub(crate) request: ArticleSearchRequest,
    pub(crate) payload: Vec<u8>,
    pub(crate) fetched_at_ms: i64,
}

/// Reduces a validated page within the core's 100-row batch limit. The core
/// accepts at most 30 rows per group, including pages from a single source.
pub(crate) fn reduce_items(
    scope: Scope,
    items: Vec<FeedItem>,
    label: &str,
) -> Result<Vec<FeedItem>, String> {
    let groups = if items.is_empty() {
        vec![SourceResult::empty()]
    } else {
        items
            .chunks(30)
            .map(|rows| SourceResult::complete(rows.to_vec()))
            .collect()
    };
    let mut reducer = Reducer::default();
    if reducer.apply_batch(scope.clone(), groups) != ApplyOutcome::Applied {
        return Err(format!(
            "{label} feed reducer rejected the validated response"
        ));
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| format!("{label} feed reducer produced no snapshot"))
}

impl HistorySearchResult {
    #[cfg(test)]
    pub(crate) fn session_only(items: Vec<FeedItem>) -> Self {
        Self {
            items,
            search_mode: None,
            event_ids: BTreeMap::new(),
            snapshot: None,
            dropped_rows: 0,
        }
    }
}

#[cfg(test)]
pub(crate) const FIXTURE_BATCH_JSON: &[u8] = br#"{
    "data": [{
        "id": "hackernews",
        "status": "success",
        "name": "Hacker News",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "fixture-rust-offline",
            "title": "How Rust makes offline apps reliable",
            "url": "https://example.test/articles/rust-offline",
            "pubDate": "2026-12-20T02:45:00Z"
        }, {
            "id": "fixture-cargo-lock",
            "title": "Cargo lockfiles keep fixture tests deterministic",
            "url": "https://example.test/articles/cargo-lock",
            "pubDate": "2026-12-20T02:30:00Z"
        }]
    }, {
        "id": "rust-blog",
        "status": "success",
        "name": "Rust Blog",
        "updatedTime": "2026-12-20T03:01:00Z",
        "items": [{
            "id": "fixture-filter-composition",
            "title": "Traits make filters composable",
            "url": "https://example.test/articles/filter-composition",
            "pubDate": "2026-12-20T02:20:00Z"
        }, {
            "id": "fixture-gui-reading",
            "title": "A small GUI for offline reading",
            "url": "https://example.test/articles/gui-reading",
            "pubDate": "2026-12-20T02:10:00Z"
        }]
    }],
    "meta": {
        "generatedAt": 1797735600000,
        "requestedSourceCount": 2,
        "resolvedSourceCount": 2,
        "partial": false,
        "omittedSourceIds": [],
        "itemCount": 4,
        "unfilteredItemCount": 4,
        "filters": {
            "sourceIds": ["hackernews", "rust-blog"],
            "columns": [],
            "types": [],
            "limit": 20
        }
    },
    "errors": []
}"#;

#[cfg(test)]
pub(crate) const FIXTURE_REMOTE_BATCH_JSON: &[u8] = br#"{
    "data": [{
        "id": "hackernews",
        "status": "success",
        "name": "Hacker News",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "fixture-rust-offline",
            "title": "How Rust makes offline apps reliable",
            "url": "https://example.test/articles/rust-offline",
            "pubDate": "2026-12-20T02:45:00Z"
        }, {
            "id": "fixture-cargo-lock",
            "title": "Cargo lockfiles keep fixture tests deterministic",
            "url": "https://example.test/articles/cargo-lock",
            "pubDate": "2026-12-20T02:30:00Z"
        }]
    }],
    "meta": {
        "generatedAt": 1797735600000,
        "requestedSourceCount": 1,
        "resolvedSourceCount": 1,
        "partial": false,
        "omittedSourceIds": [],
        "itemCount": 2,
        "unfilteredItemCount": 2,
        "filters": {
            "sourceIds": ["hackernews"],
            "columns": [],
            "types": [],
            "limit": 20
        }
    },
    "errors": []
}"#;

#[cfg(test)]
pub(crate) const FIXTURE_SOURCES_JSON: &[u8] = br#"{
    "data": {
        "sources": [{
            "id": "hackernews",
            "name": "Hacker News",
            "interval": 300,
            "color": "blue",
            "type": "rss",
            "disabled": false,
            "column": null,
            "columnName": null,
            "title": "Hacker News",
            "description": null,
            "home": "https://news.ycombinator.com",
            "redirectTo": null,
            "disableReason": null
        }, {
            "id": "disabled-source",
            "name": "Disabled source",
            "interval": 300,
            "color": "gray",
            "type": "rss",
            "disabled": true,
            "column": null,
            "columnName": null,
            "title": "Disabled source",
            "description": null,
            "home": "https://example.test/disabled",
            "redirectTo": null,
            "disableReason": "maintenance"
        }],
        "columns": []
    },
    "meta": {
        "generatedAt": 1797735600000,
        "sourceCount": 2,
        "redirectCount": 0,
        "disabledCount": 1,
        "columnCount": 0
    },
    "errors": []
}"#;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceOption {
    pub(crate) id: String,
    pub(crate) name: String,
}

pub(crate) fn fixture_sources() -> Vec<SourceOption> {
    vec![
        SourceOption {
            id: "hackernews".to_owned(),
            name: "Hacker News".to_owned(),
        },
        SourceOption {
            id: "rust-blog".to_owned(),
            name: "Rust Blog".to_owned(),
        },
    ]
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum FeedStatus {
    #[default]
    Idle,
    Refreshed,
    #[cfg(feature = "native-perf")]
    SyntheticLoaded,
    Stale,
    Error(String),
    CrawlerLoading,
    CrawlerNotDue {
        retry_after_millis: u64,
    },
    CrawlerError(String),
    RemoteLoading,
    RemoteRefreshed,
    RemoteNoSources,
    RemoteError(String),
    RemoteRefreshRequired,
    RemoteBatchError {
        node: siftivra_api::RemoteNodeIdentity,
        failure: crate::remote_feed_result::BatchFailure,
    },
    RemoteDegraded(crate::remote_feed_result::RemoteDegradedState),
    RemoteSourcesLoading,
    RemoteSourcesRefreshed,
    RemoteSourcesPendingConnection,
    RemoteSourcesError(String),
    HistoryLoading,
    HistoryRefreshed,
    HistoryPartial {
        dropped_rows: usize,
    },
    HistoryError(String),
    HistoryEventLoading,
    HistoryEventRefreshed,
    HistoryEventError(String),
}

impl FeedStatus {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Idle => "Offline fixture · no server connected".to_owned(),
            Self::Refreshed => "Local fixture refreshed.".to_owned(),
            #[cfg(feature = "native-perf")]
            Self::SyntheticLoaded => "Synthetic loaded Feed".to_owned(),
            Self::Stale => "Stale cache · refresh recommended".to_owned(),
            Self::Error(error) => format!("Fixture error: {error}"),
            Self::CrawlerLoading => "Collecting approved synthetic source…".to_owned(),
            Self::CrawlerNotDue { retry_after_millis } => {
                let seconds = retry_after_millis.div_ceil(1_000);
                format!("Retry after {seconds} s. Keeping the current articles.")
            }
            Self::CrawlerError(error) => format!("Crawler error: {error}"),
            Self::RemoteLoading => "Connecting to selected real service…".to_owned(),
            Self::RemoteRefreshed => "Remote service refreshed.".to_owned(),
            Self::RemoteNoSources => "No enabled sources for the selected service.".to_owned(),
            Self::RemoteError(error) => format!("Remote error: {error}"),
            Self::RemoteRefreshRequired => {
                "Request settings changed. Refresh to load the selected Feed.".to_owned()
            }
            Self::RemoteBatchError { failure, .. } => {
                format!("Remote error: {}", failure.summary())
            }
            Self::RemoteDegraded(degraded) => degraded.label(),
            Self::RemoteSourcesLoading => "Discovering remote sources…".to_owned(),
            Self::RemoteSourcesRefreshed => "Remote source catalog refreshed.".to_owned(),
            Self::RemoteSourcesPendingConnection => {
                "Another service's sources are ready. Connect service to display its feed."
                    .to_owned()
            }
            Self::RemoteSourcesError(error) => format!("Remote source discovery error: {error}"),
            Self::HistoryLoading => "Searching remote history…".to_owned(),
            Self::HistoryRefreshed => "Remote history search refreshed.".to_owned(),
            Self::HistoryPartial { dropped_rows } => {
                format!("Remote history search skipped {dropped_rows} invalid article row(s).")
            }
            Self::HistoryError(error) => format!("Remote history error: {error}"),
            Self::HistoryEventLoading => "Loading registered event…".to_owned(),
            Self::HistoryEventRefreshed => "Registered event page loaded.".to_owned(),
            Self::HistoryEventError(error) => format!("History event error: {error}"),
        }
    }
}

pub(crate) fn load_fixture_items() -> Result<Vec<FeedItem>, String> {
    crate::crawler_fixture::load_crawler_fixture_items()
}

/// Maps a validated source response into core feed rows. LatestNews uses an
/// item's `extra.date` before the source update time when `pubDate` is absent.
/// This keeps the normalized item time and fallback ordering consistent.
pub(crate) fn source_items_to_feed(source: SourceResponse) -> Vec<FeedItem> {
    let source_id = source.id;
    let updated_time = source.updated_time;
    source
        .items
        .into_iter()
        .map(move |item| {
            let id = item
                .id
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| item.id.to_string());
            let published_at = item
                .pub_date
                .as_ref()
                .and_then(normalize_published_at)
                .or_else(|| {
                    item.extra
                        .as_ref()
                        .and_then(|extra| extra.get("date"))
                        .and_then(normalize_published_at)
                })
                .or_else(|| normalize_published_at(&updated_time))
                .unwrap_or_else(|| original_date_value(&updated_time));
            FeedItem::new(id, item.title, item.url, published_at, source_id.clone())
        })
        .collect()
}

/// Normalizes a supported source date to UTC. RFC 3339 values retain their
/// subsecond precision. Other accepted representations follow the contract's
/// seconds-or-milliseconds and timezone rules.
pub(crate) fn normalize_published_at(value: &Value) -> Option<String> {
    if let Some(raw) = value.as_str() {
        if !raw.is_ascii() {
            return None;
        }
        if let Ok(date) = OffsetDateTime::parse(raw.trim(), &Rfc3339) {
            let ms = date.unix_timestamp_nanos() / 1_000_000;
            if !(1..=i128::from(MAX_ARTICLE_MILLISECONDS)).contains(&ms) {
                return None;
            }
            return Some(
                date.checked_to_offset(UtcOffset::UTC)
                    .and_then(|utc| utc.format(&Rfc3339).ok())
                    .unwrap_or_else(|| original_date_value(value)),
            );
        }
    }
    let milliseconds = normalize_history_since(value)?.as_u64()?;
    Some(format_unix_millis(milliseconds).unwrap_or_else(|| original_date_value(value)))
}

fn original_date_value(value: &Value) -> String {
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

/// Formats Unix milliseconds as UTC RFC 3339, using the same fractional
/// representation as parsed source dates. Years outside RFC 3339 return None.
pub(crate) fn format_unix_millis(milliseconds: u64) -> Option<String> {
    OffsetDateTime::from_unix_timestamp_nanos(i128::from(milliseconds) * 1_000_000)
        .ok()?
        .format(&Rfc3339)
        .ok()
}

#[cfg(test)]
pub(crate) fn load_remote_sources(base_url: &str) -> Result<Vec<SourceOption>, String> {
    let mut transport = UreqTransport::new();
    load_remote_sources_with_transport(base_url, &mut transport)
}

#[cfg(test)]
pub(crate) fn load_remote_sources_with_transport(
    base_url: &str,
    transport: &mut UreqTransport,
) -> Result<Vec<SourceOption>, String> {
    load_remote_sources_for_request(base_url, REMOTE_SOURCES_REQUEST_ID, transport)
}

/// Shares the enclosing operation's cancellation identity with the directory read.
#[cfg(test)]
pub(crate) fn load_remote_sources_for_request(
    base_url: &str,
    request_id: RequestId,
    transport: &mut UreqTransport,
) -> Result<Vec<SourceOption>, String> {
    load_remote_catalog_for_request(base_url, request_id, transport)
        .map(|catalog| catalog.options())
}

/// Retains the metadata from the same validated response used for source options.
pub(crate) fn load_remote_catalog_for_request(
    base_url: &str,
    request_id: RequestId,
    transport: &mut UreqTransport,
) -> Result<SourceCatalog, String> {
    let endpoint = format!("{}/api/v1/sources", base_url.trim_end_matches('/'));
    let request = HttpRequest::get(request_id, endpoint);
    let response = transport
        .send(request)
        .map_err(|error| format!("remote sources request failed: {error}"))?;
    let sources = decode_sources(response)
        .map_err(|error| format!("remote sources response decode failed: {error}"))?;
    source_catalog::validate_directory(&sources)?;
    Ok(sources.data.into())
}

pub(crate) fn validate_remote_base_url(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty() || value != raw {
        return Err("remote base URL must not have surrounding whitespace".into());
    }
    let Some(url) = safe_external_url(value) else {
        return Err("remote base URL must be an absolute HTTP(S) URL".into());
    };
    if url.contains(['?', '#']) {
        return Err("remote base URL must not contain a query or fragment".into());
    }
    Ok(url.trim_end_matches('/').to_owned())
}

pub(crate) fn source_options_for_items(items: &[FeedItem]) -> Vec<SourceOption> {
    let source_ids = items
        .iter()
        .flat_map(|item| item.source_ids.iter().cloned())
        .collect::<BTreeSet<_>>();
    source_ids
        .into_iter()
        .map(|id| SourceOption {
            name: id.clone(),
            id,
        })
        .collect()
}

pub(crate) fn apply_fixture_result(
    previous_items: &[FeedItem],
    result: Result<Vec<FeedItem>, String>,
) -> (Vec<FeedItem>, FeedStatus) {
    match result {
        Ok(items) => (items, FeedStatus::Refreshed),
        Err(error) => (previous_items.to_vec(), FeedStatus::Error(error)),
    }
}

/// Allows only the absolute HTTP(S) links that FeedItem validation accepts.
/// Direct or test-created FeedItem values still pass through this boundary
/// before they become links in the desktop UI.
pub(crate) fn safe_external_url(raw: &str) -> Option<&str> {
    let value = raw.trim();
    if value.is_empty()
        || value != raw
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return None;
    }
    let (scheme, remainder) = value.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
    let authority = &remainder[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let suffix = &authority[close + 1..];
        if !suffix.is_empty() {
            let port = suffix.strip_prefix(':')?;
            if port.is_empty() || port.parse::<u16>().is_err() {
                return None;
            }
        }
    } else {
        if authority.matches(':').count() > 1 {
            return None;
        }
        if let Some((host, port)) = authority.rsplit_once(':')
            && (host.is_empty() || port.is_empty() || port.parse::<u16>().is_err())
        {
            return None;
        }
    }
    Some(value)
}
