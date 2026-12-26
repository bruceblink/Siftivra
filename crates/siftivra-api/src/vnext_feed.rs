//! Offline-testable LatestNews adapter for the independent VNext Feed.
//! The host owns transport, cancellation and authorization.

use std::collections::BTreeSet;

use siftivra_contract::{
    SourceBatchRequest, SourceStatus, canonical_batch_source_id,
    history_since_wire_value_from_millis, normalize_history_since,
};
use siftivra_core::vnext::CanonicalArticleUrl;
use siftivra_core::vnext::feed::{
    ArticleObservation, FeedFailure, FeedProblem, FeedQuery, FeedTicket,
};

use crate::{DecodeError, HttpResponse, RequestId, decode_batch_for_request};

mod diagnostics;

/// Normalizes explicit source aliases before the query becomes a cache key.
pub fn feed_query(
    namespace: String,
    sources: impl IntoIterator<Item = String>,
    since_ms: Option<u64>,
    limit: usize,
) -> FeedQuery {
    let sources: BTreeSet<_> = sources
        .into_iter()
        .map(|source| canonical_batch_source_id(source.trim()).to_owned())
        .collect();
    FeedQuery {
        namespace,
        sources,
        since_ms,
        limit,
    }
}

/// Builds the wire request from the exact application query attached to the
/// ticket. Generation is local and is carried by the transport request ID.
pub fn batch_request(ticket: &FeedTicket) -> SourceBatchRequest {
    let query = ticket.query();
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

/// Checks the local request identity and the protocol's source, time and
/// limit echo before converting any rows to domain observations.
pub fn decode_feed(
    ticket: &FeedTicket,
    response: &HttpResponse,
) -> Result<Vec<ArticleObservation>, FeedProblem> {
    if response.request_id != RequestId::new(ticket.generation()) {
        return Err(FeedFailure::InvalidResponse.into());
    }
    let batch = decode_batch_for_request(response, &batch_request(ticket))
        .map_err(|error| match error {
            DecodeError::UnexpectedStatus { status, .. } => FeedFailure::Http(status),
            _ => FeedFailure::InvalidResponse,
        })
        .map_err(FeedProblem::from)?;
    // Validate every row before exposing source diagnostics, including rows
    // in partial or stale responses.
    let sources = diagnostics::source_diagnostics(ticket, &batch);
    let partial = batch.meta.partial || !batch.errors.is_empty();
    let stale = batch.data.iter().any(|source| {
        matches!(
            source.status,
            SourceStatus::DegradedCache | SourceStatus::StaleCache
        )
    });
    let mut observations = Vec::new();
    for source in batch.data {
        for item in source.items {
            let remote_id = match item.id {
                serde_json::Value::String(value) => value,
                serde_json::Value::Number(value) => value.to_string(),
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
            observations.push(ArticleObservation {
                source_id: source.id.clone(),
                remote_id,
                original_url: item.url,
                canonical_url,
                title: item.title,
                published_at_ms,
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
    Ok(observations)
}

#[cfg(test)]
mod tests;
