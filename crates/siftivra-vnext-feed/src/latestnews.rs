//! LatestNews explicit-source adapter. This constructs and decodes requests
//! only; the caller supplies a fixture response (no network transport starts).
use serde_json::Value;
use siftivra_api::{
    BATCH_PATH, DecodeError, HttpRequest, HttpResponse, RequestId, SourceRequestError,
    build_source_batch_request, decode_batch_for_request,
};
use siftivra_contract::{
    MAX_SOURCE_ITEMS_LIMIT, SourceBatchRequest, SourceStatus, canonical_batch_source_id,
    history_since_wire_value, normalize_history_since,
};
use siftivra_core::vnext::CanonicalArticleUrl;

use crate::{
    ArticleObservation, FeedCompletion, FeedDiagnostics, FeedFailure, FeedScope, FeedSnapshot,
    FeedStatus, FeedTicket, RemoteId, ScopeIdentity, SourceQuality, SourceReport,
    application::{CompletionKind, WireSince},
    domain::{AggregateError, aggregate},
};

/// Construct an immutable scope using the existing request builder to validate
/// the explicit source IDs and normalize the endpoint/query once. This slice
/// has no column/type expansion; aliases follow the pinned contract mapping.
pub fn explicit_scope(
    endpoint: &str,
    identity: ScopeIdentity,
    source_ids: Vec<String>,
    since: Option<&Value>,
    limit: usize,
) -> Result<FeedScope, SourceRequestError> {
    if source_ids.is_empty() {
        return Err(SourceRequestError::MissingSelector);
    }
    if source_ids.len() > 100 {
        return Err(SourceRequestError::InvalidSelectorCount);
    }
    if limit == 0 {
        return Err(SourceRequestError::InvalidLimit);
    }
    let since_ms = since
        .map(|value| timestamp(value).ok_or(SourceRequestError::InvalidSince))
        .transpose()?;
    let since = since
        .map(|raw| match history_since_wire_value(raw) {
            Some(Value::String(value)) => Ok(WireSince::Date(value)),
            Some(Value::Number(value)) => value
                .as_u64()
                .map(WireSince::Milliseconds)
                .ok_or(SourceRequestError::InvalidSince),
            _ => Err(SourceRequestError::InvalidSince),
        })
        .transpose()?;
    let endpoint =
        CanonicalArticleUrl::parse(endpoint).map_err(|_| SourceRequestError::InvalidBaseUrl)?;
    let mut sources: Vec<_> = source_ids
        .iter()
        .map(|id| canonical_batch_source_id(id.trim()).to_owned())
        .collect();
    sources.sort_unstable();
    let mut scope = FeedScope {
        endpoint: endpoint.as_str().to_owned(),
        identity,
        sources,
        since,
        since_ms,
        limit: limit.min(MAX_SOURCE_ITEMS_LIMIT),
    };
    // The shared builder rejects duplicates (including alias collisions), invalid
    // IDs, selectors, query shapes and invalid endpoints. No request is sent.
    let request =
        build_source_batch_request(RequestId::new(1), &scope.endpoint, &wire_request(&scope))?;
    scope.endpoint = request
        .url
        .strip_suffix(BATCH_PATH)
        .expect("shared batch builder appends the fixed path")
        .to_owned();
    Ok(scope)
}

fn wire_request(scope: &FeedScope) -> SourceBatchRequest {
    SourceBatchRequest {
        source_ids: scope.sources.clone(),
        columns: Vec::new(),
        types: Vec::new(),
        since: scope.since.as_ref().map(|since| match since {
            WireSince::Milliseconds(ms) => Value::from(*ms),
            WireSince::Date(date) => Value::from(date.clone()),
        }),
        limit: Some(scope.limit),
        latest: false,
    }
}

/// Build the specific wire request bound to the active application ticket.
pub fn build_request(ticket: &FeedTicket) -> Result<HttpRequest, SourceRequestError> {
    build_source_batch_request(
        RequestId::new(ticket.id()),
        &ticket.scope().endpoint,
        &wire_request(ticket.scope()),
    )
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MismatchedResponse;

/// Preserve the originating ticket. An unexpected transport ID is not a
/// completion of the active request; the caller can still receive its actual
/// response. All other outcomes are explicit and never fabricate an empty feed.
pub fn decode_response(
    ticket: &FeedTicket,
    response: &HttpResponse,
) -> Result<FeedCompletion, MismatchedResponse> {
    if response.request_id.get() != ticket.id() {
        return Err(MismatchedResponse);
    }
    let decoded = match decode_batch_for_request(response, &wire_request(ticket.scope())) {
        Ok(batch) => batch,
        Err(DecodeError::UnexpectedStatus { status, .. }) => {
            return Ok(failure(ticket, FeedFailure::Http(status)));
        }
        Err(_) => return Ok(failure(ticket, FeedFailure::InvalidResponse)),
    };

    let mut reports: Vec<_> = decoded
        .data
        .iter()
        .map(|source| SourceReport {
            source_id: source.id.trim().to_owned(),
            quality: quality(source.status),
            updated_at_ms: timestamp(&source.updated_time),
            item_count: source.items.len(),
        })
        .collect();
    reports.sort_by(|a, b| a.source_id.cmp(&b.source_id));
    let mut diagnosed_sources: Vec<_> = decoded
        .errors
        .iter()
        .filter_map(|error| error.source_id.as_deref())
        .map(|id| canonical_batch_source_id(id.trim()).to_owned())
        .collect();
    diagnosed_sources.sort_unstable();
    diagnosed_sources.dedup();
    let omitted_sources: Vec<_> = ticket
        .scope()
        .sources
        .iter()
        .filter(|id| {
            reports
                .binary_search_by(|report| report.source_id.cmp(id))
                .is_err()
        })
        .cloned()
        .collect();
    let diagnostics = FeedDiagnostics {
        sources: reports,
        omitted_sources,
        diagnosed_sources,
        error_count: decoded.errors.len(),
    };

    // The existing validator already checks the exact response partition and
    // echoes. VNext additionally requires a source-specific diagnostic for
    // every omitted source, even if it was included in the selected set.
    if diagnostics
        .omitted_sources
        .iter()
        .any(|id| diagnostics.diagnosed_sources.binary_search(id).is_err())
    {
        return Ok(retain(
            ticket,
            FeedStatus::Unavailable(FeedFailure::InvalidResponse),
            diagnostics,
        ));
    }
    if decoded.meta.partial {
        return Ok(retain(ticket, FeedStatus::Partial, diagnostics));
    }
    if diagnostics.sources.iter().any(|source| {
        matches!(
            source.quality,
            SourceQuality::DegradedCache | SourceQuality::StaleCache
        )
    }) {
        return Ok(retain(ticket, FeedStatus::Degraded, diagnostics));
    }
    let generated_at_ms = timestamp(&Value::from(decoded.meta.generated_at));
    let mut observations = Vec::with_capacity(decoded.meta.item_count);
    for source in decoded.data {
        let source_quality = quality(source.status);
        let source_updated_at_ms = timestamp(&source.updated_time);
        for item in source.items {
            // Stronger V0 URL policy is intentional. Reject the whole new
            // snapshot, rather than silently treating invalid rows as empty.
            let Ok(canonical_url) = CanonicalArticleUrl::parse(&item.url) else {
                return Ok(retain(
                    ticket,
                    FeedStatus::Unavailable(FeedFailure::InvalidIdentity),
                    diagnostics,
                ));
            };
            let remote_id = match item.id {
                Value::String(text) => RemoteId::Text(text),
                Value::Number(number) => RemoteId::Number(number.to_string()),
                _ => return Ok(failure(ticket, FeedFailure::InvalidResponse)),
            };
            let published_at_ms = item
                .pub_date
                .as_ref()
                .or_else(|| item.extra.as_ref().and_then(|extra| extra.get("date")))
                .and_then(timestamp);
            observations.push(ArticleObservation {
                source_id: source.id.trim().to_owned(),
                remote_id,
                original_url: item.url,
                canonical_url,
                title: item.title,
                published_at_ms,
                source_quality,
                source_updated_at_ms,
                observed_at_ms: generated_at_ms,
            });
        }
    }
    let articles = match aggregate(observations) {
        Ok(articles) => articles,
        Err(AggregateError::Capacity) => return Ok(failure(ticket, FeedFailure::Capacity)),
        Err(AggregateError::Collision) => {
            return Ok(failure(ticket, FeedFailure::IdentityCollision));
        }
    };
    let cached = diagnostics
        .sources
        .iter()
        .any(|source| source.quality == SourceQuality::Cache);
    let status = if articles.is_empty() {
        FeedStatus::Empty { cached }
    } else if cached {
        FeedStatus::Cached
    } else {
        FeedStatus::Ready
    };
    Ok(FeedCompletion {
        ticket: ticket.clone(),
        result: CompletionKind::Replace(
            Box::new(FeedSnapshot {
                scope: ticket.scope().clone(),
                generated_at_ms,
                sources: diagnostics.sources.clone(),
                articles,
            }),
            status,
        ),
        diagnostics,
    })
}

pub fn transport_unavailable(ticket: &FeedTicket) -> FeedCompletion {
    failure(ticket, FeedFailure::Transport)
}

fn failure(ticket: &FeedTicket, failure: FeedFailure) -> FeedCompletion {
    retain(
        ticket,
        FeedStatus::Unavailable(failure),
        FeedDiagnostics::default(),
    )
}

fn retain(ticket: &FeedTicket, status: FeedStatus, diagnostics: FeedDiagnostics) -> FeedCompletion {
    FeedCompletion {
        ticket: ticket.clone(),
        result: CompletionKind::Retain(status),
        diagnostics,
    }
}

fn timestamp(value: &Value) -> Option<u64> {
    normalize_history_since(value)?.as_u64()
}

fn quality(status: SourceStatus) -> SourceQuality {
    match status {
        SourceStatus::Success => SourceQuality::Success,
        SourceStatus::Cache => SourceQuality::Cache,
        SourceStatus::DegradedCache => SourceQuality::DegradedCache,
        SourceStatus::StaleCache => SourceQuality::StaleCache,
        SourceStatus::Empty => SourceQuality::Empty,
    }
}
