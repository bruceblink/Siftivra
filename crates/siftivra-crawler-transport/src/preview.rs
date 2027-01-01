//! A preview is separate from the scheduler and never seeds its cache.
use crate::RuntimeError;
use siftivra_crawler::{
    CrawlerHttpResponse, CrawlerOutcome, CrawlerRequestPolicy, RegistryError, SourcePolicy,
    SourceRegistry, SubscriptionState,
};
use std::sync::Arc;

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

/// UI-owned projection for a single preview. Drop or clear on profile change.
/// Neither clearing nor accepting a result acknowledges worker termination.
#[derive(Default)]
pub struct PreviewSlot {
    pending: Option<Arc<()>>,
    ready: Option<FeedPreview>,
}

/// Non-cloneable; one worker can publish one result for this operation.
pub struct PreviewTicket(Arc<()>);

pub struct PreviewReply(Arc<()>, Result<FeedPreview, RuntimeError>);

impl PreviewTicket {
    /// Run on the supervised worker, never on the UI thread.
    pub fn run(self, read: impl FnOnce() -> Result<FeedPreview, RuntimeError>) -> PreviewReply {
        PreviewReply(self.0, read())
    }
}

impl PreviewSlot {
    /// Starting a new request immediately invalidates any previous consent target.
    pub fn begin(&mut self) -> PreviewTicket {
        let token = Arc::new(());
        self.ready = None;
        self.pending = Some(token.clone());
        PreviewTicket(token)
    }

    /// Invalidate projection. The owner must separately cancel and fence transport IO.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// None means stale, including a late failure. The live reply retains its
    /// allocation, so an identity cannot be reused while a reply is in flight.
    pub fn accept(&mut self, reply: PreviewReply) -> Option<Result<(), RuntimeError>> {
        if !Arc::ptr_eq(self.pending.as_ref()?, &reply.0) {
            return None;
        }
        self.pending = None;
        Some(reply.1.map(|preview| self.ready = Some(preview)))
    }

    pub fn outcome(&self) -> Option<&CrawlerOutcome> {
        self.ready.as_ref().map(FeedPreview::outcome)
    }

    /// Only on explicit user action. A rejected confirmation requires a fresh preview.
    pub fn confirm(
        &mut self,
        current: &mut SourceRegistry,
        now: u64,
    ) -> Option<Result<(), ConfirmationError>> {
        Some(self.ready.take()?.confirm(current, now))
    }
}
