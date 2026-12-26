use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Weak};

use siftivra_crawler_transport::CrawlerRuntime;

use crate::crawler_batch::{
    CrawlRequest, CrawlerAcceptedState, CrawlerBatchError, CrawlerRefreshScope,
};

type EndpointKey = (String, String);

struct ScopeReservations {
    scope: Weak<CrawlerRefreshScope>,
    endpoints: BTreeMap<EndpointKey, CrawlerRuntime>,
}

/// Retains started-request schedules separately from UI-accepted responses.
/// Weak scope ownership releases old installations when their views disappear.
#[derive(Default)]
pub(super) struct Reservations {
    scopes: Vec<ScopeReservations>,
}

impl Reservations {
    pub(super) fn prepare(&self, request: &mut CrawlRequest) -> Result<(), CrawlerBatchError> {
        let Some(scope) = &request.spec.refresh_scope else {
            return Ok(());
        };
        if request.cancelled.load(Ordering::Acquire) {
            return Err(CrawlerBatchError::Failed("crawler batch cancelled".into()));
        }
        let saved = self
            .scopes
            .iter()
            .find(|entry| entry.scope.ptr_eq(&Arc::downgrade(scope)));
        let mut retry_at: Option<(u64, u64)> = None;
        for endpoint in &mut request.spec.endpoints {
            let key = (endpoint.source_id.clone(), endpoint.endpoint_id.clone());
            if let Some(attempted) = saved.and_then(|entry| entry.endpoints.get(&key)) {
                endpoint
                    .runtime
                    .retain_attempt_schedule(attempted, &endpoint.source_id, &endpoint.endpoint_id)
                    .map_err(|error| CrawlerBatchError::Failed(error.to_string()))?;
            }
            let deferred_item = match request.spec.discovery {
                crate::crawler_batch::DiscoveryMode::None => false,
                crate::crawler_batch::DiscoveryMode::HackerNews => {
                    endpoint.endpoint_id != "topstories"
                }
                crate::crawler_batch::DiscoveryMode::MixedHackerNews => {
                    endpoint.source_id == siftivra_crawler::HACKERNEWS_SOURCE_ID
                        && endpoint.endpoint_id != "topstories"
                }
            };
            if !deferred_item
                && let Some(next) = endpoint
                    .runtime
                    .next_allowed_at_millis(&endpoint.source_id, &endpoint.endpoint_id)
                && endpoint.now_millis < next
                && retry_at.is_none_or(|(current, _)| next > current)
            {
                retry_at = Some((next, endpoint.now_millis));
            }
        }
        match retry_at {
            Some((retry_at_millis, now_millis)) => Err(CrawlerBatchError::NotDue {
                retry_at_millis,
                now_millis,
            }),
            None => Ok(()),
        }
    }

    /// Only scheduling information is merged on the next request. The UI
    /// accepts response state after validating the ticket and complete Feed.
    pub(super) fn finish(&mut self, request: &CrawlRequest) -> Option<CrawlerAcceptedState> {
        let scope = Arc::clone(request.spec.refresh_scope.as_ref()?);
        self.scopes.retain(|entry| entry.scope.strong_count() > 0);
        let weak = Arc::downgrade(&scope);
        let index = self
            .scopes
            .iter()
            .position(|entry| entry.scope.ptr_eq(&weak));
        let entry = match index {
            Some(index) => &mut self.scopes[index],
            None => {
                self.scopes.push(ScopeReservations {
                    scope: weak,
                    endpoints: BTreeMap::new(),
                });
                self.scopes.last_mut().unwrap()
            }
        };
        for endpoint in &request.spec.endpoints {
            if endpoint
                .runtime
                .next_allowed_at_millis(&endpoint.source_id, &endpoint.endpoint_id)
                .is_some()
            {
                entry.endpoints.insert(
                    (endpoint.source_id.clone(), endpoint.endpoint_id.clone()),
                    endpoint.runtime.clone(),
                );
            }
        }
        Some(CrawlerAcceptedState {
            scope,
            endpoints: request.spec.endpoints.clone(),
            discovery_ids: request.spec.discovery_ids.clone(),
        })
    }
}
