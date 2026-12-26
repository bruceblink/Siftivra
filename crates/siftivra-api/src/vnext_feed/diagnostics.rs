//! Source diagnostics from an already validated batch envelope.

use std::collections::BTreeMap;

use siftivra_contract::{SourceBatchResponse, SourceStatus, canonical_batch_source_id};
use siftivra_core::vnext::feed::{FeedQuery, SourceDiagnostic, SourceFailureReason};

pub(super) fn source_diagnostics(
    query: &FeedQuery,
    batch: &SourceBatchResponse,
) -> Vec<SourceDiagnostic> {
    let mut reasons = BTreeMap::new();
    let mut add = |id: &str, reason: SourceFailureReason| {
        let id = canonical_batch_source_id(id.trim());
        // Only display identifiers from the requested scope with safe spelling.
        if query.sources.contains(id) && display_id(id) {
            let existing = reasons.entry(id.to_owned()).or_insert(reason);
            if *existing == SourceFailureReason::SourceError
                && reason == SourceFailureReason::Unavailable
            {
                *existing = reason;
            }
        }
    };
    for source in &batch.data {
        match source.status {
            SourceStatus::StaleCache => add(&source.id, SourceFailureReason::StaleCache),
            SourceStatus::DegradedCache => add(&source.id, SourceFailureReason::DegradedCache),
            _ => {}
        }
    }
    for error in &batch.errors {
        if let Some(id) = &error.source_id {
            let reason = match error.code.as_deref() {
                Some("SOURCE_NOT_FOUND" | "HOST_NOT_READY") => SourceFailureReason::Unavailable,
                _ => SourceFailureReason::SourceError,
            };
            add(id, reason);
        }
    }
    for id in &batch.meta.omitted_source_ids {
        add(id, SourceFailureReason::Omitted);
    }
    reasons
        .into_iter()
        .map(|(source_id, reason)| {
            let omitted = batch
                .meta
                .omitted_source_ids
                .iter()
                .any(|id| canonical_batch_source_id(id.trim()) == source_id);
            SourceDiagnostic {
                source_id,
                reason,
                omitted,
            }
        })
        .collect()
}

/// Add only safe, caller-owned source IDs to an incomplete multi-batch read.
/// Validated source diagnostics take precedence over inferred request status.
pub(super) fn incomplete_batches(
    sources: &mut Vec<SourceDiagnostic>,
    current: &FeedQuery,
    remaining: impl IntoIterator<Item = String>,
    current_unverified: bool,
) {
    let mut reasons: BTreeMap<_, _> = std::mem::take(sources)
        .into_iter()
        .map(|diagnostic| (diagnostic.source_id.clone(), diagnostic))
        .collect();
    let mut add = |id: String, reason| {
        if display_id(&id) {
            reasons.entry(id.clone()).or_insert(SourceDiagnostic {
                source_id: id,
                reason,
                omitted: false,
            });
        }
    };
    if current_unverified {
        for id in &current.sources {
            add(id.clone(), SourceFailureReason::Unverified);
        }
    }
    for id in remaining {
        add(id, SourceFailureReason::NotRequested);
    }
    *sources = reasons.into_values().collect();
}

fn display_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}
