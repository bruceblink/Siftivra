use std::collections::BTreeSet;

use siftivra_api::{
    HttpTransport, SourceBatchRequest, UreqTransport, build_source_batch_request,
    decode_batch_for_request,
};
use siftivra_contract::SourceStatus;
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};

use crate::remote_feed_result::RemoteFeedResult;

use super::{DEFAULT_REMOTE_SOURCE_ID, REMOTE_FEED_REQUEST_ID, source_items_to_feed};

#[cfg(test)]
mod batch_tests;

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
    let request_context = SourceBatchRequest {
        source_ids: source_ids.to_vec(),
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
    let stale = batch.data.iter().any(|source| {
        !source.items.is_empty()
            && matches!(
                source.status,
                SourceStatus::StaleCache | SourceStatus::DegradedCache
            )
    });
    let partial = batch.meta.partial;
    let omitted_source_ids = batch.meta.omitted_source_ids;
    let errors = batch.errors;
    let mut sources: Vec<_> = batch
        .data
        .into_iter()
        .map(|source| SourceResult::complete(source_items_to_feed(source)))
        .collect();
    // A validated response may omit every source. Preserve the existing empty
    // projection while the response metadata carries the degraded state.
    if sources.is_empty() {
        sources.push(SourceResult::empty());
    }
    let mut reducer = Reducer::default();
    if reducer.apply_source_batch(Scope::from("remote"), sources) != ApplyOutcome::Applied {
        return Err("remote feed reducer rejected the validated response".into());
    }
    let items = reducer
        .snapshot("remote")
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "remote feed reducer produced no snapshot".to_owned())?;
    let mut article_ids = BTreeSet::new();
    if items
        .iter()
        .any(|item| !article_ids.insert(item.id.as_str()))
    {
        return Err("remote feed contains conflicting article IDs for different URLs".into());
    }
    Ok(RemoteFeedResult::from_parts(
        partial,
        stale,
        omitted_source_ids,
        items,
        errors,
    ))
}
