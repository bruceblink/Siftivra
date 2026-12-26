//! Source diagnostics from an already validated batch envelope.

use std::collections::BTreeMap;

use siftivra_contract::{SourceBatchResponse, SourceStatus, canonical_batch_source_id};
use siftivra_core::vnext::feed::{FeedTicket, SourceDiagnostic, SourceFailureReason};

pub(super) fn source_diagnostics(
    ticket: &FeedTicket,
    batch: &SourceBatchResponse,
) -> Vec<SourceDiagnostic> {
    let mut reasons = BTreeMap::new();
    let mut add = |id: &str, reason: SourceFailureReason| {
        let id = canonical_batch_source_id(id.trim());
        // Only display identifiers from the requested scope with safe spelling.
        if ticket.query().sources.contains(id) && display_id(id) {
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

fn display_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 160
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}
