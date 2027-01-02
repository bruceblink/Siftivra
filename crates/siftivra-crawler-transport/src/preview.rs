//! A preview is separate from the scheduler and never seeds its cache.
use crate::{CrawlerRequestId, CrawlerTransport, RuntimeError};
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

/// Keep policy failures distinct from local persistence failures.
#[derive(Debug, Eq, PartialEq)]
pub enum SaveError<E> {
    Confirmation(ConfirmationError),
    Storage(E),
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
    native: Option<NativeControl>,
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

// Each preview owns a separate transport. A late cancellation therefore
// never accumulates in the scheduler or affects another profile.
struct NativeControl(CrawlerTransport, CrawlerRequestId);

/// One explicit read. Move this to the supervised worker, not the scheduler.
pub struct NativePreview {
    ticket: PreviewTicket,
    transport: CrawlerTransport,
    id: CrawlerRequestId,
}

impl NativePreview {
    pub fn read(
        self,
        registry: &SourceRegistry,
        source: &str,
        endpoint: &str,
        now: u64,
    ) -> PreviewReply {
        self.ticket.run(|| {
            self.transport
                .preview_for_confirmation(self.id, registry, source, endpoint, now)
        })
    }
}

impl Drop for PreviewSlot {
    fn drop(&mut self) {
        self.clear();
    }
}

impl PreviewSlot {
    /// Starting a new request immediately invalidates any previous consent target.
    pub fn begin(&mut self) -> PreviewTicket {
        let token = Arc::new(());
        self.clear();
        self.pending = Some(token.clone());
        PreviewTicket(token)
    }

    /// A new preview invalidates the old one before the worker can read.
    pub fn begin_native(&mut self, id: CrawlerRequestId) -> NativePreview {
        let ticket = self.begin();
        let transport = CrawlerTransport::new();
        self.native = Some(NativeControl(transport.clone(), id));
        NativePreview {
            ticket,
            transport,
            id,
        }
    }

    /// Fence the reply and request cooperative cancellation. A blocked
    /// socket still needs its deadline; the supervisor must join the worker.
    pub fn clear(&mut self) {
        self.pending = None;
        self.ready = None;
        if let Some(NativeControl(transport, id)) = self.native.take() {
            transport.cancel(id);
        }
    }

    /// None means stale, including a late failure. The live reply retains its
    /// allocation, so an identity cannot be reused while a reply is in flight.
    pub fn accept(&mut self, reply: PreviewReply) -> Option<Result<(), RuntimeError>> {
        if !Arc::ptr_eq(self.pending.as_ref()?, &reply.0) {
            return None;
        }
        self.pending = None;
        self.native = None;
        Some(reply.1.map(|preview| self.ready = Some(preview)))
    }

    pub fn outcome(&self) -> Option<&CrawlerOutcome> {
        self.ready.as_ref().map(FeedPreview::outcome)
    }

    /// Consume a preview once. Only publish the staged opt-in after a successful
    /// write. Run off the UI thread with exclusive ownership of this profile.
    /// The caller must bind the writer to that profile and commit atomically.
    /// An existing opt-in in this profile is revalidated, not registered again.
    /// Restore persisted choices before use; this is not a registry export.
    pub fn confirm_with_save<E>(
        &mut self,
        current: &mut SourceRegistry,
        now: u64,
        save: impl FnOnce(&str, &str) -> Result<(), E>,
    ) -> Option<Result<(), SaveError<E>>> {
        let preview = self.ready.take()?;
        if preview.subscription == Some(SubscriptionState::OptedIn) {
            return Some(
                preview
                    .confirm(current, now)
                    .map_err(SaveError::Confirmation),
            );
        }
        let mut staged = current.clone();
        let source = preview.source.source_id().to_owned();
        let endpoint = preview.endpoint.clone();
        Some(
            preview
                .confirm(&mut staged, now)
                .map_err(SaveError::Confirmation)
                .and_then(|()| save(&source, &endpoint).map_err(SaveError::Storage))
                .map(|()| *current = staged),
        )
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TransportStatus;

    #[test]
    fn native_preview_cancellation_is_local_even_with_shared_numeric_ids() {
        let mut slot = PreviewSlot::default();
        let first = slot.begin_native(41);
        let second = slot.begin_native(41);
        assert_eq!(
            first.transport.take_rejection(41),
            Some(TransportStatus::Cancelled)
        );
        assert_eq!(second.transport.take_rejection(41), None);
        slot.clear();
        assert_eq!(
            second.transport.take_rejection(41),
            Some(TransportStatus::Cancelled)
        );
        let third = slot.begin_native(42);
        drop(slot);
        assert_eq!(
            third.transport.take_rejection(42),
            Some(TransportStatus::Cancelled)
        );
    }
}
