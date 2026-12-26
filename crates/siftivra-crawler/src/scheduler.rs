//! Deterministic, bounded scheduling for approved crawler endpoints.
//!
//! The scheduler does not open sockets, persist state, or create threads. It
//! gates one endpoint at a time, hands a caller a lease for transport work,
//! and applies the resulting bounded response through [`crate::apply_response`].
//! A minimum interval is reserved when a lease starts, so a failed or
//! cancelled request cannot create an unbounded retry loop.

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;

use crate::backoff::FailureBackoff;
use crate::source_registry::{RegistryError, SourceRegistry};
use crate::{
    CrawlerEndpoint, CrawlerHttpResponse, CrawlerOutcome, CrawlerState, ResponseValidators,
    UnreachableReason, apply_response,
};

/// A source and endpoint identity. Release and commit endpoints remain
/// independent scheduling keys.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct EndpointKey {
    source_id: String,
    endpoint_id: String,
}

impl EndpointKey {
    fn new(source_id: &str, endpoint_id: &str) -> Self {
        Self {
            source_id: source_id.to_owned(),
            endpoint_id: endpoint_id.to_owned(),
        }
    }
}

#[derive(Clone, Debug)]
struct ScheduledEndpoint {
    endpoint: CrawlerEndpoint,
    state: CrawlerState,
    next_allowed_at_millis: Option<u64>,
    in_flight: bool,
    generation: u64,
    backoff: FailureBackoff,
}

/// A caller-owned lease for one bounded transport request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CrawlLease {
    key: EndpointKey,
    generation: u64,
    endpoint: CrawlerEndpoint,
    validators: ResponseValidators,
    cursor: Option<String>,
}

impl CrawlLease {
    /// Returns the endpoint that the approved transport may fetch.
    pub fn endpoint(&self) -> &CrawlerEndpoint {
        &self.endpoint
    }

    /// Returns conditional request validators retained from the last result.
    pub fn validators(&self) -> &ResponseValidators {
        &self.validators
    }

    /// Returns the cursor retained before this request started.
    pub fn cursor(&self) -> Option<&str> {
        self.cursor.as_deref()
    }
}

/// A deterministic scheduler for already approved and opted-in endpoints.
#[derive(Clone, Debug, Default)]
pub struct CrawlerScheduler {
    endpoints: BTreeMap<EndpointKey, ScheduledEndpoint>,
    jitter: RandomState,
}

impl CrawlerScheduler {
    /// Creates a scheduler containing one exact endpoint from the registry.
    pub fn from_registry(
        registry: &SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<Self, SchedulerError> {
        let mut scheduler = Self::default();
        scheduler.add_from_registry(registry, source_id, endpoint_id, now_millis)?;
        Ok(scheduler)
    }

    /// Adds one approved, active and explicitly opted-in endpoint.
    pub fn add_from_registry(
        &mut self,
        registry: &SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<(), SchedulerError> {
        let endpoint = registry
            .endpoint_for_schedule(source_id, endpoint_id, now_millis)
            .map_err(SchedulerError::Registry)?;
        let key = EndpointKey::new(source_id, endpoint_id);
        if self.endpoints.contains_key(&key) {
            return Err(SchedulerError::DuplicateEndpoint {
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        self.endpoints.insert(
            key,
            ScheduledEndpoint {
                endpoint,
                state: CrawlerState::default(),
                next_allowed_at_millis: None,
                in_flight: false,
                generation: 0,
                backoff: FailureBackoff::default(),
            },
        );
        Ok(())
    }

    /// Starts a request when the endpoint is due and not already running.
    pub fn try_start(
        &mut self,
        registry: &SourceRegistry,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<CrawlLease, SchedulerError> {
        let registered_endpoint = registry
            .endpoint_for_schedule(source_id, endpoint_id, now_millis)
            .map_err(SchedulerError::Registry)?;
        let key = EndpointKey::new(source_id, endpoint_id);
        let scheduled =
            self.endpoints
                .get_mut(&key)
                .ok_or_else(|| SchedulerError::UnknownEndpoint {
                    source_id: source_id.to_owned(),
                    endpoint_id: endpoint_id.to_owned(),
                })?;
        if scheduled.endpoint != registered_endpoint {
            return Err(SchedulerError::EndpointChanged {
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        if scheduled.in_flight {
            return Err(SchedulerError::InFlight);
        }
        if let Some(next_allowed_at_millis) = scheduled.next_allowed_at_millis
            && now_millis < next_allowed_at_millis
        {
            return Err(SchedulerError::NotDue {
                next_allowed_at_millis,
            });
        }
        scheduled.generation = scheduled
            .generation
            .checked_add(1)
            .ok_or(SchedulerError::GenerationOverflow)?;
        scheduled.in_flight = true;
        scheduled.next_allowed_at_millis = Some(next_allowed_at(
            now_millis,
            scheduled.endpoint.request_policy.min_interval,
        ));
        Ok(CrawlLease {
            key,
            generation: scheduled.generation,
            endpoint: scheduled.endpoint.clone(),
            validators: scheduled.state.validators.clone(),
            cursor: scheduled.state.cursor.clone(),
        })
    }

    /// Applies one transport result and releases the lease.
    pub fn finish(
        &mut self,
        registry: &SourceRegistry,
        lease: CrawlLease,
        response: &CrawlerHttpResponse,
        observed_at_millis: u64,
        next_cursor: Option<&str>,
    ) -> Result<CrawlerOutcome, SchedulerError> {
        self.finish_with(
            registry,
            lease,
            response,
            observed_at_millis,
            |endpoint, state| {
                let outcome =
                    apply_response(endpoint, response, state, observed_at_millis, next_cursor);
                let action = backoff_action(&outcome);
                (outcome, action)
            },
        )
    }

    /// Completes a topstories request under the same lease and registry checks.
    pub fn finish_hackernews_story_ids(
        &mut self,
        registry: &SourceRegistry,
        lease: CrawlLease,
        response: &CrawlerHttpResponse,
        observed_at_millis: u64,
    ) -> Result<Result<crate::HackerNewsStoryIds, Box<CrawlerOutcome>>, SchedulerError> {
        self.finish_hackernews_story_ids_with_snapshot(
            registry,
            lease,
            response,
            observed_at_millis,
            None,
        )
    }

    /// Reuses only the caller's accepted ID snapshot for a validated 304 response.
    pub fn finish_hackernews_story_ids_with_snapshot(
        &mut self,
        registry: &SourceRegistry,
        lease: CrawlLease,
        response: &CrawlerHttpResponse,
        observed_at_millis: u64,
        previous: Option<&crate::HackerNewsStoryIds>,
    ) -> Result<Result<crate::HackerNewsStoryIds, Box<CrawlerOutcome>>, SchedulerError> {
        self.finish_with(
            registry,
            lease,
            response,
            observed_at_millis,
            |endpoint, state| {
                let result = crate::http_adapter::discovery::apply_hackernews_story_ids_response(
                    endpoint,
                    response,
                    state,
                    observed_at_millis,
                    previous,
                );
                let action = match &result {
                    Ok(_) => BackoffAction::Recover,
                    Err(outcome) => backoff_action(outcome),
                };
                (result, action)
            },
        )
    }

    fn finish_with<T>(
        &mut self,
        registry: &SourceRegistry,
        lease: CrawlLease,
        response: &CrawlerHttpResponse,
        observed_at_millis: u64,
        apply: impl FnOnce(&CrawlerEndpoint, &mut CrawlerState) -> (T, BackoffAction),
    ) -> Result<T, SchedulerError> {
        if let Err(error) = self.revalidate_lease(registry, &lease, observed_at_millis) {
            if let Some(scheduled) = self.endpoints.get_mut(&lease.key)
                && scheduled.in_flight
                && scheduled.generation == lease.generation
            {
                scheduled.in_flight = false;
            }
            return Err(error);
        }
        let sample = self.jitter.hash_one((&lease.key, lease.generation));
        let scheduled = self.current_lease_mut(&lease)?;
        let (outcome, action) = apply(&scheduled.endpoint, &mut scheduled.state);
        scheduled.in_flight = false;
        let interval = scheduled.endpoint.request_policy.min_interval;
        let minimum = next_allowed_at(observed_at_millis, interval);
        let local_deadline = match action {
            BackoffAction::Limited | BackoffAction::Failed => {
                next_allowed_at(observed_at_millis, scheduled.backoff.fail(interval, sample))
            }
            BackoffAction::Recover => {
                scheduled.backoff.recover();
                minimum
            }
            BackoffAction::Neutral => minimum,
        };
        let server_deadline = response
            .headers
            .retry_after
            .as_deref()
            .filter(|_| matches!(action, BackoffAction::Limited))
            .and_then(|value| crate::retry_after::duration(value, observed_at_millis))
            .map(|delay| next_allowed_at(observed_at_millis, delay))
            .unwrap_or(minimum);
        scheduled.next_allowed_at_millis = Some(
            scheduled
                .next_allowed_at_millis
                .unwrap_or(minimum)
                .max(minimum)
                .max(local_deadline)
                .max(server_deadline),
        );
        Ok(outcome)
    }

    /// Cancels a lease without changing the last accepted crawler state.
    ///
    /// The reserved interval remains in force. This keeps cancellation from
    /// becoming an implicit immediate retry path.
    pub fn cancel(&mut self, lease: CrawlLease, now_millis: u64) -> Result<(), SchedulerError> {
        let scheduled = self.current_lease_mut(&lease)?;
        scheduled.in_flight = false;
        let next = next_allowed_at(now_millis, scheduled.endpoint.request_policy.min_interval);
        scheduled.next_allowed_at_millis =
            Some(scheduled.next_allowed_at_millis.unwrap_or(next).max(next));
        Ok(())
    }

    /// Returns the accepted crawler state for one endpoint.
    pub fn state(&self, source_id: &str, endpoint_id: &str) -> Option<&CrawlerState> {
        self.endpoints
            .get(&EndpointKey::new(source_id, endpoint_id))
            .map(|scheduled| &scheduled.state)
    }

    /// Returns the next earliest start time reserved for one endpoint.
    pub fn next_allowed_at_millis(&self, source_id: &str, endpoint_id: &str) -> Option<u64> {
        self.endpoints
            .get(&EndpointKey::new(source_id, endpoint_id))
            .and_then(|scheduled| scheduled.next_allowed_at_millis)
    }

    /// Retains a completed attempt's reservation without accepting its response.
    /// Both schedulers must refer to the same endpoint and have no active lease.
    pub fn retain_attempt_schedule(
        &mut self,
        attempted: &Self,
        source_id: &str,
        endpoint_id: &str,
    ) -> Result<(), SchedulerError> {
        let key = EndpointKey::new(source_id, endpoint_id);
        let other = attempted
            .endpoints
            .get(&key)
            .ok_or(SchedulerError::StaleLease)?;
        let current = self
            .endpoints
            .get_mut(&key)
            .ok_or(SchedulerError::StaleLease)?;
        if current.endpoint != other.endpoint {
            return Err(SchedulerError::EndpointChanged {
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        if current.in_flight || other.in_flight {
            return Err(SchedulerError::InFlight);
        }
        current.next_allowed_at_millis = current
            .next_allowed_at_millis
            .max(other.next_allowed_at_millis);
        // A completed later attempt can reset the streak even if its batch
        // was rejected by the caller. An older attempt cannot restore it.
        match other.generation.cmp(&current.generation) {
            std::cmp::Ordering::Greater => {
                current.backoff = other.backoff;
                current.generation = other.generation;
            }
            std::cmp::Ordering::Equal => {
                current.backoff.failures = current.backoff.failures.max(other.backoff.failures);
            }
            std::cmp::Ordering::Less => {}
        }
        Ok(())
    }

    fn current_lease_mut(
        &mut self,
        lease: &CrawlLease,
    ) -> Result<&mut ScheduledEndpoint, SchedulerError> {
        let scheduled = self
            .endpoints
            .get_mut(&lease.key)
            .ok_or(SchedulerError::StaleLease)?;
        if !scheduled.in_flight || scheduled.generation != lease.generation {
            return Err(SchedulerError::StaleLease);
        }
        Ok(scheduled)
    }

    fn revalidate_lease(
        &self,
        registry: &SourceRegistry,
        lease: &CrawlLease,
        now_millis: u64,
    ) -> Result<(), SchedulerError> {
        let endpoint = registry
            .endpoint_for_schedule(&lease.key.source_id, &lease.key.endpoint_id, now_millis)
            .map_err(SchedulerError::Registry)?;
        if endpoint != lease.endpoint {
            return Err(SchedulerError::EndpointChanged {
                source_id: lease.key.source_id.clone(),
                endpoint_id: lease.key.endpoint_id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum BackoffAction {
    Limited,
    Failed,
    Recover,
    Neutral,
}

fn backoff_action(outcome: &CrawlerOutcome) -> BackoffAction {
    match outcome {
        CrawlerOutcome::RateLimited { .. }
        | CrawlerOutcome::Unreachable {
            reason: UnreachableReason::Server { status: 503 },
        } => BackoffAction::Limited,
        CrawlerOutcome::Unreachable {
            reason:
                UnreachableReason::Server { .. }
                | UnreachableReason::Timeout
                | UnreachableReason::ConnectionFailed,
        } => BackoffAction::Failed,
        CrawlerOutcome::Parsed { .. }
        | CrawlerOutcome::NotModified {
            retained_batch: Some(_),
        } => BackoffAction::Recover,
        _ => BackoffAction::Neutral,
    }
}

fn next_allowed_at(now_millis: u64, interval: std::time::Duration) -> u64 {
    let interval_millis = interval.as_millis().try_into().unwrap_or(u64::MAX);
    now_millis.saturating_add(interval_millis)
}

/// Scheduler errors are returned before a transport request can start.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SchedulerError {
    Registry(RegistryError),
    UnknownEndpoint {
        source_id: String,
        endpoint_id: String,
    },
    DuplicateEndpoint {
        source_id: String,
        endpoint_id: String,
    },
    EndpointChanged {
        source_id: String,
        endpoint_id: String,
    },
    NotDue {
        next_allowed_at_millis: u64,
    },
    InFlight,
    StaleLease,
    GenerationOverflow,
}

impl std::fmt::Display for SchedulerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Registry(error) => error.fmt(formatter),
            Self::UnknownEndpoint {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} is unknown"
            ),
            Self::DuplicateEndpoint {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} exists"
            ),
            Self::EndpointChanged {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} changed after registration"
            ),
            Self::NotDue {
                next_allowed_at_millis,
            } => write!(
                formatter,
                "endpoint is not due until {next_allowed_at_millis}"
            ),
            Self::InFlight => formatter.write_str("endpoint already has an in-flight request"),
            Self::StaleLease => formatter.write_str("crawler lease is stale"),
            Self::GenerationOverflow => formatter.write_str("crawler lease generation overflowed"),
        }
    }
}

impl std::error::Error for SchedulerError {}
