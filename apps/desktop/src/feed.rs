use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;
use siftivra_api::{
    ArticleSearchRequest, HistoryClient, HttpRequest, HttpTransport, RequestId, SourceBatchRequest,
    UreqTransport, build_source_batch_request, decode_batch_for_request, decode_sources,
};
use siftivra_contract::{ArticleSearchResponse, SourceResponse, normalize_history_since};
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

use crate::history_event::history_items_with_events;
use crate::remote_feed_result::RemoteFeedResult;

pub(crate) const ALL_SOURCES: &str = "all";
pub(crate) const DEFAULT_REMOTE_BASE_URL: &str = "https://news.likanug.top";
pub(crate) const REMOTE_BASE_URL_ENV: &str = "SIFTIVRA_REMOTE_BASE_URL";
pub(crate) const HISTORY_QUERY_ENV: &str = "SIFTIVRA_HISTORY_QUERY";
pub(crate) const DEFAULT_HISTORY_QUERY: &str = "rust";
pub(crate) const DEFAULT_REMOTE_SOURCE_ID: &str = "hackernews";
pub(crate) const REMOTE_FEED_REQUEST_ID: RequestId = RequestId::new(1);
pub(crate) const REMOTE_SOURCES_REQUEST_ID: RequestId = RequestId::new(2);
pub(crate) const REMOTE_HISTORY_REQUEST_ID: RequestId = RequestId::new(3);
pub(crate) const REMOTE_HISTORY_EVENT_REQUEST_ID: RequestId = RequestId::new(4);

pub(crate) struct HistorySearchResult {
    pub(crate) items: Vec<FeedItem>,
    pub(crate) event_ids: BTreeMap<String, String>,
    pub(crate) snapshot: Option<HistorySnapshotWrite>,
}

pub(crate) struct HistorySnapshotWrite {
    pub(crate) base_url: String,
    pub(crate) request: ArticleSearchRequest,
    pub(crate) payload: Vec<u8>,
    pub(crate) fetched_at_ms: i64,
}

impl HistorySearchResult {
    #[cfg(test)]
    pub(crate) fn session_only(items: Vec<FeedItem>) -> Self {
        Self {
            items,
            event_ids: BTreeMap::new(),
            snapshot: None,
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
    Stale,
    Error(String),
    RemoteLoading,
    RemoteRefreshed,
    RemoteError(String),
    RemoteDegraded(crate::remote_feed_result::RemoteDegradedState),
    RemoteSourcesLoading,
    RemoteSourcesRefreshed,
    RemoteSourcesError(String),
    HistoryLoading,
    HistoryRefreshed,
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
            Self::Stale => "Stale cache · refresh recommended".to_owned(),
            Self::Error(error) => format!("Fixture error: {error}"),
            Self::RemoteLoading => "Connecting to selected real service…".to_owned(),
            Self::RemoteRefreshed => "Remote service refreshed.".to_owned(),
            Self::RemoteError(error) => format!("Remote error: {error}"),
            Self::RemoteDegraded(degraded) => degraded.label(),
            Self::RemoteSourcesLoading => "Discovering remote sources…".to_owned(),
            Self::RemoteSourcesRefreshed => "Remote source catalog refreshed.".to_owned(),
            Self::RemoteSourcesError(error) => format!("Remote source discovery error: {error}"),
            Self::HistoryLoading => "Searching remote history…".to_owned(),
            Self::HistoryRefreshed => "Remote history search refreshed.".to_owned(),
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

/// Loads a validated feed from an explicitly selected LatestNews base URL.
///
/// The desktop defaults to [`load_fixture_items`]. Callers opt into this
/// helper only when they intentionally provide a remote base URL.
pub fn load_remote_items(base_url: &str) -> Result<Vec<FeedItem>, String> {
    match load_remote_items_for_source(base_url, DEFAULT_REMOTE_SOURCE_ID)? {
        RemoteFeedResult::Complete(items) => Ok(items),
        RemoteFeedResult::Degraded(degraded) => Err(degraded.legacy_error()),
    }
}

pub(crate) fn load_remote_items_for_source(
    base_url: &str,
    source_id: &str,
) -> Result<RemoteFeedResult, String> {
    let mut transport = UreqTransport::new();
    load_remote_items_for_source_with_transport(base_url, source_id, &mut transport)
}

pub(crate) fn load_remote_items_for_source_with_transport(
    base_url: &str,
    source_id: &str,
    transport: &mut UreqTransport,
) -> Result<RemoteFeedResult, String> {
    let request_context = SourceBatchRequest {
        source_ids: vec![source_id.to_owned()],
        columns: Vec::new(),
        types: Vec::new(),
        since: None,
        limit: Some(20),
        latest: false,
    };
    let request = build_source_batch_request(REMOTE_FEED_REQUEST_ID, base_url, &request_context)
        .map_err(|error| format!("remote request build failed: {error}"))?;
    let response = transport
        .send(request)
        .map_err(|error| format!("remote request failed: {error}"))?;
    let batch = decode_batch_for_request(response, &request_context)
        .map_err(|error| format!("remote response decode failed: {error}"))?;
    let partial = batch.meta.partial;
    let omitted_source_ids = batch.meta.omitted_source_ids.clone();
    let errors = batch.errors.clone();
    let items: Vec<_> = batch
        .data
        .into_iter()
        .flat_map(source_items_to_feed)
        .collect();
    let scope = Scope::from("remote");
    let items = reduce_items(scope, items, "remote")?;
    Ok(RemoteFeedResult::from_parts(
        partial,
        omitted_source_ids,
        items,
        errors,
    ))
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
            let published_value = item
                .pub_date
                .as_ref()
                .filter(|value| normalize_history_since(value).is_some())
                .or_else(|| {
                    item.extra
                        .as_ref()
                        .and_then(|extra| extra.get("date"))
                        .filter(|value| normalize_history_since(value).is_some())
                })
                .unwrap_or(&updated_time);
            let published_at = display_published_at(published_value);
            FeedItem::new(id, item.title, item.url, published_at, source_id.clone())
        })
        .collect()
}

/// Keeps source-provided date strings intact and formats numeric Unix dates
/// before they reach the Rune text layer. A malformed or out-of-display-range
/// number remains visible as the original JSON value instead of being replaced
/// with a fabricated timestamp.
fn display_published_at(value: &Value) -> String {
    if is_numeric_timestamp(value)
        && let Some(milliseconds) = normalize_history_since(value).and_then(|value| value.as_u64())
        && let Some(formatted) = format_unix_millis(milliseconds)
    {
        return formatted;
    }
    value
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| value.to_string())
}

fn is_numeric_timestamp(value: &Value) -> bool {
    match value {
        Value::Number(_) => true,
        Value::String(value) => is_numeric_timestamp_string(value.trim()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => false,
    }
}

fn is_numeric_timestamp_string(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        index = 1;
    }
    if index == bytes.len() {
        return false;
    }
    let mut digits = 0;
    let mut dots = 0;
    for byte in &bytes[index..] {
        if byte.is_ascii_digit() {
            digits += 1;
        } else if *byte == b'.' {
            dots += 1;
            if dots > 1 {
                return false;
            }
        } else {
            return false;
        }
    }
    digits > 0
}

/// Formats a validated positive Unix millisecond value as UTC RFC 3339.
///
/// The contract accepts a larger range than the four digit year supported by
/// this compact display formatter. Values outside that display range return
/// `None` and remain visible in their original representation.
fn format_unix_millis(milliseconds: u64) -> Option<String> {
    const MILLIS_PER_DAY: u64 = 86_400_000;
    const MILLIS_PER_HOUR: u64 = 3_600_000;
    const MILLIS_PER_MINUTE: u64 = 60_000;
    const MILLIS_PER_SECOND: u64 = 1_000;

    let days = i64::try_from(milliseconds / MILLIS_PER_DAY).ok()?;
    let day_millis = milliseconds % MILLIS_PER_DAY;
    let (year, month, day) = civil_date_from_days(days)?;
    if !(0..=9_999).contains(&year) {
        return None;
    }
    let hour = day_millis / MILLIS_PER_HOUR;
    let minute = (day_millis % MILLIS_PER_HOUR) / MILLIS_PER_MINUTE;
    let second = (day_millis % MILLIS_PER_MINUTE) / MILLIS_PER_SECOND;
    let millisecond = day_millis % MILLIS_PER_SECOND;
    Some(if millisecond == 0 {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
    } else {
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millisecond:03}Z")
    })
}

/// Converts days since 1970-01-01 to a proleptic Gregorian calendar date.
/// This is the bounded inverse of the date arithmetic used by the core feed
/// sorter and does not allocate or depend on a platform time zone database.
fn civil_date_from_days(days: i64) -> Option<(i64, u8, u8)> {
    let z = days.checked_add(719_468)?;
    let era = if z >= 0 {
        z / 146_097
    } else {
        (z - 146_096) / 146_097
    };
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    let month = u8::try_from(month).ok()?;
    let day = u8::try_from(day).ok()?;
    Some((year, month, day))
}

/// Loads a validated history search only after the caller explicitly selects
/// the history scene. The request is read-only and uses the same bounded
/// native transport and contract decode boundary as the other remote paths.
#[cfg(test)]
pub(crate) fn load_remote_history(base_url: &str, query: &str) -> Result<Vec<FeedItem>, String> {
    load_remote_history_snapshot(base_url, query).map(|load| load.items)
}

pub(crate) fn history_request(query: &str) -> ArticleSearchRequest {
    ArticleSearchRequest {
        query: query.trim().to_owned(),
        source_id: None,
        since: None,
        limit: 20,
    }
}

pub(crate) fn load_remote_history_snapshot(
    base_url: &str,
    query: &str,
) -> Result<HistorySearchResult, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("history query must not be empty".into());
    }
    let request = history_request(query);
    let mut client = HistoryClient::new(base_url, UreqTransport::new())
        .map_err(|error| format!("history client setup failed: {error}"))?;
    let response = client
        .search(REMOTE_HISTORY_REQUEST_ID, &request)
        .map_err(|error| format!("history request failed: {error}"))?;
    let payload = serde_json::to_vec(&response)
        .map_err(|_| "history response serialization failed".to_owned())?;
    let fetched_at_ms = response.meta.generated_at as i64;
    let (items, event_ids) = history_items_with_events(response.data.items);
    reduce_items(Scope::from("remote-history"), items, "remote history").map(|items| {
        HistorySearchResult {
            event_ids,
            snapshot: Some(HistorySnapshotWrite {
                base_url: base_url.trim_end_matches('/').to_owned(),
                request,
                payload,
                fetched_at_ms,
            }),
            items,
        }
    })
}

pub(crate) fn history_result_from_payload(
    request: &ArticleSearchRequest,
    payload: &[u8],
) -> Result<HistorySearchResult, String> {
    let response = serde_json::from_slice::<ArticleSearchResponse>(payload)
        .map_err(|_| "persisted history payload is invalid JSON".to_owned())?;
    response
        .validate(request)
        .map_err(|_| "persisted history payload failed contract validation".to_owned())?;
    let (items, event_ids) = history_items_with_events(response.data.items);
    reduce_items(
        Scope::from("remote-history"),
        items,
        "persisted remote history",
    )
    .map(|items| HistorySearchResult {
        items,
        event_ids,
        snapshot: None,
    })
}

fn reduce_items(scope: Scope, items: Vec<FeedItem>, label: &str) -> Result<Vec<FeedItem>, String> {
    let mut reducer = Reducer::default();
    if !matches!(
        reducer.apply(scope.clone(), SourceResult::complete(items)),
        ApplyOutcome::Applied
    ) {
        return Err(format!(
            "{label} feed reducer rejected the validated response"
        ));
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| format!("{label} feed reducer produced no snapshot"))
}

#[cfg(test)]
pub(crate) fn load_remote_sources(base_url: &str) -> Result<Vec<SourceOption>, String> {
    let mut transport = UreqTransport::new();
    load_remote_sources_with_transport(base_url, &mut transport)
}

pub(crate) fn load_remote_sources_with_transport(
    base_url: &str,
    transport: &mut UreqTransport,
) -> Result<Vec<SourceOption>, String> {
    let endpoint = format!("{}/api/v1/sources", base_url.trim_end_matches('/'));
    let request = HttpRequest::get(REMOTE_SOURCES_REQUEST_ID, endpoint);
    let response = transport
        .send(request)
        .map_err(|error| format!("remote sources request failed: {error}"))?;
    let sources = decode_sources(response)
        .map_err(|error| format!("remote sources response decode failed: {error}"))?;
    Ok(sources
        .data
        .sources
        .into_iter()
        .filter(|source| !source.disabled)
        .map(|source| {
            let name = source
                .title
                .filter(|title| !title.trim().is_empty())
                .unwrap_or(source.name);
            SourceOption {
                id: source.id,
                name,
            }
        })
        .collect())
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
