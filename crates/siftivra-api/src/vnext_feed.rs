//! Offline-testable LatestNews adapter for the independent VNext Feed.
//! The host owns transport, cancellation and authorization.

use std::collections::BTreeSet;

use siftivra_contract::{
    SourceBatchRequest, SourceStatus, canonical_batch_source_id,
    history_since_wire_value_from_millis, normalize_history_since,
};
use siftivra_core::vnext::CanonicalArticleUrl;
use siftivra_core::vnext::feed::{
    ArticleObservation, FeedFailure, FeedProblem, FeedQuery, FeedRead, FeedScope, FeedTicket,
    MAX_FEED_QUERY_SOURCES, RemoteIdKind,
};

use crate::{DecodeError, HttpResponse, RequestId, decode_batch_for_request};

mod connection;
mod diagnostics;
mod freshness;
pub mod history;
mod history_wire;
pub mod session;
pub mod worker;
pub use connection::FeedSource;
pub use connection::{ConnectionError, FeedConnection};
#[cfg(test)]
pub(super) mod test_support;

/// A read reserves this many consecutive wire IDs before it is submitted.
const MAX_FEED_WIRE_REQUESTS: usize =
    MAX_FEED_QUERY_SOURCES.div_ceil(crate::source_request::MAX_SOURCE_SELECTOR_COUNT);

/// Normalizes explicit source aliases before the query becomes a cache key.
pub fn feed_query(
    scope: FeedScope,
    sources: impl IntoIterator<Item = String>,
    since_ms: Option<u64>,
    limit: usize,
) -> FeedQuery {
    let sources: BTreeSet<_> = sources
        .into_iter()
        .map(|source| canonical_batch_source_id(source.trim()).to_owned())
        .collect();
    FeedQuery {
        scope,
        sources,
        since_ms,
        limit,
    }
}

/// Builds the wire request from the exact application query attached to the
/// ticket. This describes one response for queries of at most 100 sources.
/// Larger queries are split by `FeedConnection::fetch` before sending.
pub fn batch_request(ticket: &FeedTicket) -> SourceBatchRequest {
    query_batch_request(ticket.query())
}

fn query_batch_request(query: &FeedQuery) -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids: query.sources.iter().cloned().collect(),
        columns: Vec::new(),
        types: Vec::new(),
        since: query
            .since_ms
            .and_then(history_since_wire_value_from_millis),
        limit: Some(query.limit),
        latest: false,
    }
}

/// Checks a single batch's request identity and source, time and limit echo
/// before converting any rows to domain observations.
pub fn decode_feed(
    ticket: &FeedTicket,
    response: &HttpResponse,
) -> Result<Vec<ArticleObservation>, FeedProblem> {
    decode_feed_for_request(
        ticket.query(),
        response,
        RequestId::new(ticket.generation()),
    )
    .map(|read| read.observations)
}

fn decode_feed_for_request(
    query: &FeedQuery,
    response: &HttpResponse,
    request_id: RequestId,
) -> Result<FeedRead, FeedProblem> {
    if !request_id.is_valid() || response.request_id != request_id {
        return Err(FeedFailure::InvalidResponse.into());
    }
    let batch = decode_batch_for_request(response, &query_batch_request(query))
        .map_err(|error| match error {
            DecodeError::UnexpectedStatus { status, .. } => FeedFailure::Http(status),
            _ => FeedFailure::InvalidResponse,
        })
        .map_err(FeedProblem::from)?;
    // Validate every row before exposing source diagnostics, including rows
    // in partial or stale responses.
    let sources = diagnostics::source_diagnostics(query, &batch);
    let partial = batch.meta.partial || !batch.errors.is_empty();
    let stale = batch.data.iter().any(|source| {
        matches!(
            source.status,
            SourceStatus::DegradedCache | SourceStatus::StaleCache
        )
    });
    let observed_at_ms = freshness::numeric_milliseconds(batch.meta.generated_at);
    let mut read = FeedRead::default();
    for source in batch.data {
        // The validated response echo permits surrounding whitespace.
        let source_id = source.id.trim().to_owned();
        if let Some(update) = freshness::source_update(source.status, &source.updated_time) {
            read.source_updates.insert(source_id.clone(), update);
        }
        for item in source.items {
            let (remote_id, remote_id_kind) = match item.id {
                serde_json::Value::String(value) => (value, RemoteIdKind::Text),
                serde_json::Value::Number(value) => (value.to_string(), RemoteIdKind::Number),
                _ => return Err(FeedFailure::InvalidResponse.into()),
            };
            let canonical_url =
                CanonicalArticleUrl::parse(&item.url).map_err(|_| FeedFailure::InvalidResponse)?;
            let published_at_ms = match item.pub_date.or_else(|| {
                item.extra
                    .as_ref()
                    .and_then(|extra| extra.get("date"))
                    .cloned()
            }) {
                Some(value) => Some(
                    normalize_history_since(&value)
                        .and_then(|value| value.as_u64())
                        .ok_or(FeedFailure::InvalidResponse)?,
                ),
                None => None,
            };
            read.observations.push(ArticleObservation {
                source_id: source_id.clone(),
                remote_id,
                remote_id_kind,
                original_url: item.url,
                canonical_url,
                title: item.title,
                published_at_ms,
                observed_at_ms,
            });
        }
    }
    if partial || stale {
        return Err(FeedProblem {
            failure: if partial {
                FeedFailure::Partial
            } else {
                FeedFailure::Stale
            },
            sources,
        });
    }
    Ok(read)
}

#[cfg(test)]
mod tests;
