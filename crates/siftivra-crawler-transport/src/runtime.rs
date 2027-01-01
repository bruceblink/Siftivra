//! One-shot crawler runtime orchestration.
//!
//! `CrawlerRuntime` is the small boundary between the in-memory source policy,
//! the deterministic scheduler and the native transport. It owns the registry
//! snapshot so callers can revoke or opt out an endpoint and have the next
//! start or write-back fail closed. It does not create threads or persist
//! state; a desktop worker can call `run_once` from its own bounded task.

use siftivra_crawler::{
    CrawlLease, CrawlerHttpResponse, CrawlerOutcome, CrawlerScheduler, CrawlerState,
    HackerNewsStoryIds, SchedulerError, SourceRegistry,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::{CrawlerGet, CrawlerRequestId, CrawlerTransport, TransportError};

/// The runtime can fail before a crawler response reaches the scheduler.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RuntimeError {
    Scheduler(SchedulerError),
    Transport(TransportError),
}

impl std::fmt::Display for RuntimeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Scheduler(error) => error.fmt(formatter),
            Self::Transport(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for RuntimeError {}

impl From<siftivra_crawler::RegistryError> for RuntimeError {
    fn from(error: siftivra_crawler::RegistryError) -> Self {
        Self::Scheduler(SchedulerError::Registry(error))
    }
}

impl From<SchedulerError> for RuntimeError {
    fn from(error: SchedulerError) -> Self {
        Self::Scheduler(error)
    }
}

impl From<TransportError> for RuntimeError {
    fn from(error: TransportError) -> Self {
        Self::Transport(error)
    }
}

/// A bounded one-shot crawler runtime for explicitly opted-in endpoints.
#[derive(Clone, Debug)]
pub struct CrawlerRuntime {
    registry: SourceRegistry,
    scheduler: CrawlerScheduler,
    getter: Arc<dyn CrawlerGet>,
}

impl CrawlerRuntime {
    /// Creates a runtime only when the selected source endpoint is currently
    /// approved, active, unexpired and explicitly opted in.
    pub fn from_registry(
        registry: SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<Self, RuntimeError> {
        Self::from_registry_with_getter(
            registry,
            source_id,
            endpoint_id,
            now_millis,
            Arc::new(CrawlerTransport::new()),
        )
    }

    /// Creates a runtime with an injected, read-only GET implementation.
    ///
    /// The source policy and scheduler still validate every endpoint before
    /// and after a request. This boundary supports bounded local test services
    /// without changing the default native transport.
    pub fn from_registry_with_getter(
        registry: SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        getter: Arc<dyn CrawlerGet>,
    ) -> Result<Self, RuntimeError> {
        let scheduler =
            CrawlerScheduler::from_registry(&registry, source_id, endpoint_id, now_millis)?;
        Ok(Self {
            registry,
            scheduler,
            getter,
        })
    }

    /// Returns the owned registry for read-only inspection.
    pub fn registry(&self) -> &SourceRegistry {
        &self.registry
    }

    /// Returns the owned registry for explicit policy changes such as revoke
    /// or opt-out. The next start and finish revalidate against this value.
    pub fn registry_mut(&mut self) -> &mut SourceRegistry {
        &mut self.registry
    }

    /// Marks a request as cancelled before or during transport work.
    pub fn cancel_request(&self, request_id: CrawlerRequestId) {
        self.getter.cancel(request_id);
    }

    /// Marks a request as superseded before or during transport work.
    pub fn fence_request(&self, request_id: CrawlerRequestId) {
        self.getter.fence(request_id);
    }

    /// Starts one bounded request lease after live registry validation.
    pub fn start(
        &mut self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<CrawlLease, RuntimeError> {
        self.scheduler
            .try_start(&self.registry, source_id, endpoint_id, now_millis)
            .map_err(RuntimeError::Scheduler)
    }

    /// Applies a transport response and releases the lease. Registry changes
    /// after `start` make this return a scheduler error without changing the
    /// accepted crawler state.
    pub fn finish(
        &mut self,
        lease: CrawlLease,
        response: &CrawlerHttpResponse,
        observed_at_millis: u64,
        next_cursor: Option<&str>,
    ) -> Result<CrawlerOutcome, RuntimeError> {
        self.scheduler
            .finish(
                &self.registry,
                lease,
                response,
                observed_at_millis,
                next_cursor,
            )
            .map_err(RuntimeError::Scheduler)
    }

    /// Cancels one lease and keeps the endpoint's minimum interval reserved.
    pub fn cancel_lease(&mut self, lease: CrawlLease, now_millis: u64) -> Result<(), RuntimeError> {
        self.scheduler
            .cancel(lease, now_millis)
            .map_err(RuntimeError::Scheduler)
    }

    /// Runs one complete bounded crawl. Transport errors release the lease
    /// without changing the last accepted batch or cursor. Timeout and cancel
    /// responses are passed to the scheduler so it can retain `CrawlerState`
    /// invariants through `apply_response`.
    pub fn run_once(
        &mut self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        request_id: Option<CrawlerRequestId>,
        next_cursor: Option<&str>,
    ) -> Result<CrawlerOutcome, RuntimeError> {
        let lease = self.start(source_id, endpoint_id, now_millis)?;
        let (lease, response, observed_at) = self.get(lease, request_id, now_millis)?;
        self.finish(lease, &response, observed_at, next_cursor)
    }

    /// Fetches one approved topstories endpoint and validates its ordered IDs.
    /// No article snapshot is committed by this operation.
    pub fn run_hackernews_story_ids_once(
        &mut self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        request_id: Option<CrawlerRequestId>,
    ) -> Result<Result<HackerNewsStoryIds, Box<CrawlerOutcome>>, RuntimeError> {
        self.run_hackernews_story_ids_with_snapshot(
            source_id,
            endpoint_id,
            now_millis,
            request_id,
            None,
        )
    }

    /// A 304 response may reuse the ID set accepted by the caller's last complete batch.
    pub fn run_hackernews_story_ids_with_snapshot(
        &mut self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        request_id: Option<CrawlerRequestId>,
        previous: Option<&HackerNewsStoryIds>,
    ) -> Result<Result<HackerNewsStoryIds, Box<CrawlerOutcome>>, RuntimeError> {
        let lease = self.start(source_id, endpoint_id, now_millis)?;
        let (lease, response, observed_at) = self.get(lease, request_id, now_millis)?;
        self.scheduler
            .finish_hackernews_story_ids_with_snapshot(
                &self.registry,
                lease,
                &response,
                observed_at,
                previous,
            )
            .map_err(RuntimeError::Scheduler)
    }

    /// Keeps the lease owned until the transport returns. Throttled responses
    /// use the receipt time so a relative Retry-After cannot expire during I/O.
    fn get(
        &mut self,
        lease: CrawlLease,
        request_id: Option<CrawlerRequestId>,
        now_millis: u64,
    ) -> Result<(CrawlLease, CrawlerHttpResponse, u64), RuntimeError> {
        let started = Instant::now();
        let response = match self
            .getter
            .get(request_id, lease.endpoint(), lease.validators())
        {
            Ok(response) => response,
            Err(error) => {
                self.cancel_lease(lease, now_millis)?;
                return Err(RuntimeError::Transport(error));
            }
        };
        let observed_at = if matches!(response.status, Some(429 | 503))
            && response.headers.retry_after.is_some()
        {
            receipt_time(now_millis, started.elapsed())
        } else {
            now_millis
        };
        Ok((lease, response, observed_at))
    }

    /// Returns the accepted crawler state for one endpoint.
    pub fn state(&self, source_id: &str, endpoint_id: &str) -> Option<&CrawlerState> {
        self.scheduler.state(source_id, endpoint_id)
    }

    /// Returns the next reserved start time for one endpoint.
    pub fn next_allowed_at_millis(&self, source_id: &str, endpoint_id: &str) -> Option<u64> {
        self.scheduler
            .next_allowed_at_millis(source_id, endpoint_id)
    }

    /// Keeps the request interval from a completed attempt while retaining this
    /// runtime's accepted response state. The endpoint definitions must match.
    pub fn retain_attempt_schedule(
        &mut self,
        attempted: &Self,
        source_id: &str,
        endpoint_id: &str,
    ) -> Result<(), RuntimeError> {
        self.scheduler
            .retain_attempt_schedule(&attempted.scheduler, source_id, endpoint_id)
            .map_err(RuntimeError::Scheduler)
    }
}

/// Converts elapsed I/O to a conservative millisecond receipt timestamp.
pub(super) fn receipt_time(start_millis: u64, elapsed: Duration) -> u64 {
    let elapsed_millis = elapsed.as_nanos().div_ceil(1_000_000);
    start_millis.saturating_add(u64::try_from(elapsed_millis).unwrap_or(u64::MAX))
}
