use std::collections::BTreeSet;

use siftivra_api::{
    ArticleSearchRequest, FixtureTransport, HistoryClient, HttpRequest, HttpTransport, RequestId,
    SourceBatchRequest, UreqTransport, build_source_batch_request, decode_batch,
    decode_batch_for_request, decode_sources,
};
use siftivra_contract::{ArticleSearchItem, ArticleSearchResponse, BatchResponse};
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

pub(crate) const ALL_SOURCES: &str = "all";
pub(crate) const DEFAULT_REMOTE_BASE_URL: &str = "https://news.likanug.top";
pub(crate) const REMOTE_BASE_URL_ENV: &str = "SIFTIVRA_REMOTE_BASE_URL";
pub(crate) const HISTORY_QUERY_ENV: &str = "SIFTIVRA_HISTORY_QUERY";
pub(crate) const DEFAULT_HISTORY_QUERY: &str = "rust";
pub(crate) const DEFAULT_REMOTE_SOURCE_ID: &str = "hackernews";
pub(crate) const REMOTE_FEED_REQUEST_ID: RequestId = RequestId::new(1);
pub(crate) const REMOTE_SOURCES_REQUEST_ID: RequestId = RequestId::new(2);

pub(crate) struct HistorySearchResult {
    pub(crate) items: Vec<FeedItem>,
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
            snapshot: None,
        }
    }
}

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
    Error(String),
    RemoteLoading,
    RemoteRefreshed,
    RemoteError(String),
    RemoteSourcesLoading,
    RemoteSourcesRefreshed,
    RemoteSourcesError(String),
    HistoryLoading,
    HistoryRefreshed,
    HistoryError(String),
}

impl FeedStatus {
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Idle => "Offline fixture · no server connected".to_owned(),
            Self::Refreshed => "Local fixture refreshed.".to_owned(),
            Self::Error(error) => format!("Fixture error: {error}"),
            Self::RemoteLoading => "Connecting to selected real service…".to_owned(),
            Self::RemoteRefreshed => "Remote service refreshed.".to_owned(),
            Self::RemoteError(error) => format!("Remote error: {error}"),
            Self::RemoteSourcesLoading => "Discovering remote sources…".to_owned(),
            Self::RemoteSourcesRefreshed => "Remote source catalog refreshed.".to_owned(),
            Self::RemoteSourcesError(error) => format!("Remote source discovery error: {error}"),
            Self::HistoryLoading => "Searching remote history…".to_owned(),
            Self::HistoryRefreshed => "Remote history search refreshed.".to_owned(),
            Self::HistoryError(error) => format!("Remote history error: {error}"),
        }
    }
}

pub(crate) fn load_fixture_items() -> Result<Vec<FeedItem>, String> {
    let mut transport = FixtureTransport::new().batch(FIXTURE_BATCH_JSON);
    let request = HttpRequest::post(RequestId::new(1), transport.batch_url(), b"{}");
    let response = transport
        .send(request)
        .map_err(|error| format!("fixture request failed: {error}"))?;
    let batch = decode_batch(response)
        .map_err(|error| format!("fixture response decode failed: {error}"))?;

    let items: Vec<_> = batch
        .data
        .into_iter()
        .flat_map(|source| {
            let source_id = source.id;
            source.items.into_iter().map(move |item| {
                let id = item
                    .id
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| item.id.to_string());
                let published_at = item
                    .pub_date
                    .as_ref()
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string())
                    })
                    .unwrap_or_default();
                FeedItem::new(id, item.title, item.url, published_at, source_id.clone())
            })
        })
        .collect();
    let scope = Scope::from("offline-fixture");
    reduce_items(scope, items, "fixture")
}

/// Loads a validated feed from an explicitly selected LatestNews base URL.
///
/// The desktop defaults to [`load_fixture_items`]. Callers opt into this
/// helper only when they intentionally provide a remote base URL.
pub fn load_remote_items(base_url: &str) -> Result<Vec<FeedItem>, String> {
    load_remote_items_for_source(base_url, DEFAULT_REMOTE_SOURCE_ID)
}

pub(crate) fn load_remote_items_for_source(
    base_url: &str,
    source_id: &str,
) -> Result<Vec<FeedItem>, String> {
    let mut transport = UreqTransport::new();
    load_remote_items_for_source_with_transport(base_url, source_id, &mut transport)
}

pub(crate) fn load_remote_items_for_source_with_transport(
    base_url: &str,
    source_id: &str,
    transport: &mut UreqTransport,
) -> Result<Vec<FeedItem>, String> {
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
    if let Some(error) = remote_batch_error(&batch) {
        return Err(error);
    }

    let items: Vec<_> = batch
        .data
        .into_iter()
        .flat_map(|source| {
            let source_id = source.id;
            source.items.into_iter().map(move |item| {
                let id = item
                    .id
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| item.id.to_string());
                let published_at = item
                    .pub_date
                    .as_ref()
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string())
                    })
                    .unwrap_or_default();
                FeedItem::new(id, item.title, item.url, published_at, source_id.clone())
            })
        })
        .collect();
    let scope = Scope::from("remote");
    reduce_items(scope, items, "remote")
}

fn remote_batch_error(batch: &BatchResponse) -> Option<String> {
    if !batch.meta.partial && batch.errors.is_empty() {
        return None;
    }
    let detail = batch
        .errors
        .first()
        .map(|error| {
            error
                .source_id
                .as_deref()
                .map(|source_id| format!("{source_id}: {}", error.message))
                .unwrap_or_else(|| error.message.clone())
        })
        .unwrap_or_else(|| "no source detail".to_owned());
    let kind = if batch.meta.partial {
        "partial"
    } else {
        "error"
    };
    Some(format!("remote response {kind}: {detail}"))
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
        .search(RequestId::new(3), &request)
        .map_err(|error| format!("history request failed: {error}"))?;
    let payload = serde_json::to_vec(&response)
        .map_err(|_| "history response serialization failed".to_owned())?;
    let fetched_at_ms = response.meta.generated_at as i64;
    let items = history_items(response.data.items);
    reduce_items(Scope::from("remote-history"), items, "remote history").map(|items| {
        HistorySearchResult {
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

pub(crate) fn history_items_from_payload(
    request: &ArticleSearchRequest,
    payload: &[u8],
) -> Result<Vec<FeedItem>, String> {
    let response = serde_json::from_slice::<ArticleSearchResponse>(payload)
        .map_err(|_| "persisted history payload is invalid JSON".to_owned())?;
    response
        .validate(request)
        .map_err(|_| "persisted history payload failed contract validation".to_owned())?;
    reduce_items(
        Scope::from("remote-history"),
        history_items(response.data.items),
        "persisted remote history",
    )
}

fn history_items(items: Vec<ArticleSearchItem>) -> Vec<FeedItem> {
    items
        .into_iter()
        .map(|item| {
            let source_id = item
                .source_ids
                .first()
                .cloned()
                .unwrap_or_else(|| "history".to_owned());
            let published_at = item
                .published_at
                .map(|value| {
                    value
                        .as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| value.to_string())
                })
                .unwrap_or_else(|| "unknown".to_owned());
            FeedItem::new(
                item.article_key,
                item.title,
                item.canonical_url,
                published_at,
                source_id,
            )
        })
        .collect()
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
