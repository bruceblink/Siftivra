//! A preview is separate from the scheduler and never seeds its cache.
use crate::RuntimeError;
use siftivra_crawler::{
    CrawlerHttpResponse, CrawlerOutcome, CrawlerRequestPolicy, RegistryError, SourcePolicy,
    SourceRegistry, SubscriptionState,
};

#[derive(Debug, Eq, PartialEq)]
pub enum ConfirmationError {
    NotParsed,
    Changed,
    Policy(RegistryError),
}

/// Owned by the current UI request. Discard on cancellation, replacement or
/// profile change. Only an explicit user confirmation should consume it.
pub struct FeedPreview {
    source: SourcePolicy,
    endpoint: String,
    subscription: Option<SubscriptionState>,
    outcome: CrawlerOutcome,
}

impl FeedPreview {
    pub(super) fn read(
        registry: &SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now: u64,
        get: impl FnOnce(&str, &CrawlerRequestPolicy) -> Result<CrawlerHttpResponse, RuntimeError>,
    ) -> Result<Self, RuntimeError> {
        let outcome = registry.try_preview_feed_once(source_id, endpoint_id, now, get)?;
        let source = registry
            .source(source_id)
            .ok_or_else(|| RegistryError::UnknownSource(source_id.to_owned()))?;
        Ok(Self {
            source: source.clone(),
            endpoint: endpoint_id.to_owned(),
            subscription: registry.subscription_state(source_id, endpoint_id),
            outcome,
        })
    }

    pub(super) fn into_outcome(self) -> CrawlerOutcome {
        self.outcome
    }

    pub fn outcome(&self) -> &CrawlerOutcome {
        &self.outcome
    }

    /// Recheck the policy against the live registry and current time, not
    /// the worker's snapshot. No caller-supplied replacement URL or IDs.
    pub fn confirm(self, current: &mut SourceRegistry, now: u64) -> Result<(), ConfirmationError> {
        if !matches!(self.outcome, CrawlerOutcome::Parsed { .. }) {
            return Err(ConfirmationError::NotParsed);
        }
        let id = self.source.source_id();
        if current.source(id) != Some(&self.source)
            || current.subscription_state(id, &self.endpoint) != self.subscription
        {
            return Err(ConfirmationError::Changed);
        }
        current
            .opt_in(id, &self.endpoint, now)
            .map_err(ConfirmationError::Policy)
    }
}
