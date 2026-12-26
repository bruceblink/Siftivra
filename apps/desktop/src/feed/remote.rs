use std::collections::{BTreeMap, BTreeSet};

use siftivra_api::{
    DecodeError, HttpRequest, HttpTransport, ResponseError, SourceBatchRequest, TransportError,
    UreqTransport, build_source_batch_request, decode_batch_for_request,
};
use siftivra_contract::{SourceStatus, canonical_batch_source_id};
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

use crate::remote_feed_result::{BatchFailure, FeedLoadError, RemoteFeedResult};

use super::{DEFAULT_REMOTE_SOURCE_ID, REMOTE_FEED_REQUEST_ID, source_items_to_feed};

#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod batched_tests;

const MAX_SOURCES_PER_REQUEST: usize = 100;
const MAX_SOURCES_PER_REFRESH: usize = 512;
const ITEMS_PER_SOURCE: usize = 20;
type SourceSelections = BTreeMap<String, BTreeSet<String>>;

/// Resolve the same pinned redirects as the service before dividing requests.
/// Keep the selected directory IDs for each canonical source.
fn selected_sources(source_ids: &[String]) -> Result<(Vec<String>, SourceSelections), String> {
    let mut requested = BTreeSet::new();
    let mut canonical = BTreeSet::new();
    let mut ordered = Vec::new();
    let mut selections = SourceSelections::new();
    for source in source_ids {
        let source = source.trim();
        if !requested.insert(source) {
            return Err("remote feed contains duplicate source IDs".into());
        }
        let resolved = canonical_batch_source_id(source);
        if canonical.insert(resolved) {
            ordered.push(resolved.to_owned());
        }
        selections
            .entry(resolved.to_owned())
            .or_default()
            .insert(source.to_owned());
    }
    Ok((ordered, selections))
}

/// Loads a validated feed from an explicitly selected LatestNews base URL.
///
/// The desktop defaults to the offline fixture. Callers opt into this helper
/// only when they intentionally provide a remote base URL.
pub fn load_remote_items(base_url: &str) -> Result<Vec<FeedItem>, String> {
    match load_remote_items_for_source(base_url, DEFAULT_REMOTE_SOURCE_ID)? {
        RemoteFeedResult::Complete(items) | RemoteFeedResult::Stale(items) => Ok(items),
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
    load_remote_items_for_sources_with_transport(base_url, &[source_id.to_owned()], transport)
}

pub(crate) fn load_remote_items_for_sources_with_transport(
    base_url: &str,
    source_ids: &[String],
    transport: &mut UreqTransport,
) -> Result<RemoteFeedResult, String> {
    load_remote_items_for_sources_since_with_transport(base_url, source_ids, None, transport)
        .map_err(|error| error.to_string())
}

/// Uses one UTC millisecond cutoff for every batch in this refresh.
pub(crate) fn load_remote_items_for_sources_since_with_transport(
    base_url: &str,
    source_ids: &[String],
    since_ms: Option<u64>,
    transport: &mut UreqTransport,
) -> Result<RemoteFeedResult, FeedLoadError> {
    if source_ids.is_empty() || source_ids.len() > MAX_SOURCES_PER_REFRESH {
        return Err(format!("remote feed requires 1 to {MAX_SOURCES_PER_REFRESH} sources").into());
    }
    let (source_ids, selections) = selected_sources(source_ids)?;
    let requests = build_batch_requests(base_url, &source_ids, since_ms)?;
    let mut batches = Vec::new();
    let mut resolved_ids = BTreeSet::new();
    let mut omitted_source_ids = Vec::new();
    let mut errors = Vec::new();
    let mut partial = false;
    let mut stale = false;
    let mut sent = 0;
    for (context, request) in requests {
        sent += context.source_ids.len();
        let failure =
            |message| batch_failure(message, &context, &selections, source_ids.len(), sent);
        let response = match transport.send(request) {
            Ok(response) => response,
            Err(_) if transport.is_cancelled(REMOTE_FEED_REQUEST_ID) => {
                return Err("remote feed request cancelled".to_owned().into());
            }
            Err(error) => return Err(failure(transport_failure(error))),
        };
        if transport.is_cancelled(REMOTE_FEED_REQUEST_ID) {
            return Err("remote feed request cancelled".to_owned().into());
        }
        let batch = decode_batch_for_request(response, &context)
            .map_err(|error| failure(response_failure(error)))?;
        partial |= batch.meta.partial;
        stale |= batch.data.iter().any(|source| {
            !source.items.is_empty()
                && matches!(
                    source.status,
                    SourceStatus::StaleCache | SourceStatus::DegradedCache
                )
        });
        omitted_source_ids.extend(batch.meta.omitted_source_ids);
        errors.extend(batch.errors);
        let mut sources = Vec::new();
        for source in batch.data {
            if !resolved_ids.insert(source.id.clone()) {
                return Err("remote feed contains duplicate resolved source IDs"
                    .to_owned()
                    .into());
            }
            sources.push(SourceResult::complete(source_items_to_feed(source)));
        }
        batches.push(sources);
    }
    // An entirely omitted response still produces an empty result carrying
    // the degraded metadata. No intermediate batch reaches the UI.
    if batches.iter().all(Vec::is_empty) {
        batches = vec![vec![SourceResult::empty()]];
    }
    let mut reducer = Reducer::default();
    if reducer.apply_source_batches(Scope::from("remote"), batches) != ApplyOutcome::Applied {
        return Err("remote feed reducer rejected the validated response"
            .to_owned()
            .into());
    }
    if transport.is_cancelled(REMOTE_FEED_REQUEST_ID) {
        return Err("remote feed request cancelled".to_owned().into());
    }
    let mut items = reducer
        .snapshot("remote")
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "remote feed reducer produced no snapshot".to_owned())?;
    // The directory may expose a legacy ID without its canonical ID. Use
    // only the IDs selected from that directory for filtering and counts.
    for item in &mut items {
        item.source_ids = std::mem::take(&mut item.source_ids)
            .into_iter()
            .flat_map(|source| {
                selections
                    .get(&source)
                    .cloned()
                    .unwrap_or_else(|| [source].into())
            })
            .collect();
    }
    let mut article_ids = BTreeSet::new();
    if items
        .iter()
        .any(|item| !article_ids.insert(item.id.as_str()))
    {
        return Err(
            "remote feed contains conflicting article IDs for different URLs"
                .to_owned()
                .into(),
        );
    }
    let mut result =
        RemoteFeedResult::from_parts(partial, stale, omitted_source_ids, items, errors);
    if let RemoteFeedResult::Degraded(degraded) = &mut result {
        record_diagnosed_aliases(degraded, &selections);
    }
    Ok(result)
}

/// Build and validate every request before starting IO. Each response is
/// checked against its own context using the same cancellation identity.
fn build_batch_requests(
    base_url: &str,
    source_ids: &[String],
    since_ms: Option<u64>,
) -> Result<Vec<(SourceBatchRequest, HttpRequest)>, String> {
    source_ids
        .chunks(MAX_SOURCES_PER_REQUEST)
        .map(|sources| {
            let context = SourceBatchRequest {
                source_ids: sources.to_vec(),
                columns: Vec::new(),
                types: Vec::new(),
                since: since_ms.map(serde_json::Value::from),
                limit: Some(ITEMS_PER_SOURCE),
                latest: false,
            };
            let request = build_source_batch_request(REMOTE_FEED_REQUEST_ID, base_url, &context)
                .map_err(|error| format!("remote request build failed: {error}"))?;
            Ok((context, request))
        })
        .collect()
}

fn batch_failure(
    message: String,
    context: &SourceBatchRequest,
    selections: &SourceSelections,
    total: usize,
    sent: usize,
) -> FeedLoadError {
    if total <= MAX_SOURCES_PER_REQUEST {
        return FeedLoadError::Request(message);
    }
    let requested = context
        .source_ids
        .iter()
        .map(|id| {
            let aliases = selections
                .get(id)
                .into_iter()
                .flatten()
                .filter(|alias| *alias != id)
                .cloned()
                .collect();
            (id.clone(), aliases)
        })
        .collect();
    FeedLoadError::Batch(BatchFailure {
        message,
        requested,
        not_requested: total - sent,
        diagnostic_page: 0,
    })
}

fn transport_failure(error: TransportError) -> String {
    match error {
        TransportError::Response(retry @ ResponseError::RetryAfter { .. }) => {
            format!("remote request deferred: {retry}")
        }
        TransportError::Response(ResponseError::Network { kind, .. }) => {
            format!("remote request failed: {kind:?} network error")
        }
        TransportError::Response(ResponseError::BodyTooLarge { .. }) => {
            "remote response exceeds the size limit".into()
        }
        _ => "remote request failed".into(),
    }
}

fn response_failure(error: DecodeError) -> String {
    match error {
        DecodeError::UnexpectedStatus { status, .. } => {
            format!("remote request failed: HTTP {status}")
        }
        DecodeError::InvalidJson { .. } => "remote response decode failed: invalid JSON".into(),
        DecodeError::EmptyBody { .. } => "remote response decode failed: empty body".into(),
        DecodeError::BodyTooLarge { .. } => "remote response exceeds the size limit".into(),
        _ => "remote response decode failed: data violates the wire contract".into(),
    }
}

fn record_diagnosed_aliases(
    degraded: &mut crate::remote_feed_result::RemoteDegradedState,
    selections: &SourceSelections,
) {
    let diagnosed: BTreeSet<_> = degraded
        .omitted_source_ids
        .iter()
        .map(String::as_str)
        .chain(
            degraded
                .errors
                .iter()
                .filter_map(|error| error.source_id.as_deref()),
        )
        .collect();
    for id in diagnosed {
        if let Some(selected) = selections.get(id) {
            let aliases: BTreeSet<_> = selected
                .iter()
                .filter(|source| source.as_str() != id)
                .cloned()
                .collect();
            if !aliases.is_empty() {
                degraded.selected_aliases.insert(id.to_owned(), aliases);
            }
        }
    }
}
