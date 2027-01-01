//! Runs a bounded group of endpoint requests as one Feed update.
//!
//! Each endpoint is validated by its runtime and mapped through the existing
//! contract boundary. A failed endpoint retains the complete previous Feed.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use siftivra_core::feed::FeedItem;
use siftivra_core::refresh::Ticket;
use siftivra_crawler_transport::{CrawlerRequestId, CrawlerRuntime};

use crate::crawler_outcome::outcome_to_feed_result;
use crate::crawler_projection::project_items_to_feed;
use crate::remote_feed_result::{RemoteDegradedState, RemoteErrorDetail, RemoteFeedResult};

#[path = "crawler_batch/scoped.rs"]
pub(crate) mod scoped;

/// One refresh can collect only this many endpoints on the worker.
pub(crate) const MAX_ENDPOINTS_PER_REFRESH: usize = 6;

/// Discovery may register more descriptors than it requests in one batch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DiscoveryMode {
    None,
    HackerNews,
    MixedHackerNews,
}

/// Identifies one synthetic installation and supplies its clock.
/// A replacement installation always receives a distinct scope.
pub(crate) struct CrawlerRefreshScope {
    clock: Box<dyn Fn() -> u64 + Send + Sync>,
}

impl CrawlerRefreshScope {
    pub(crate) fn new(clock: impl Fn() -> u64 + Send + Sync + 'static) -> Self {
        Self {
            clock: Box::new(clock),
        }
    }

    pub(crate) fn now(&self) -> u64 {
        (self.clock)()
    }
}

#[derive(Clone)]
pub(crate) struct CrawlerEndpointRequest {
    pub(crate) runtime: CrawlerRuntime,
    pub(crate) source_id: String,
    pub(crate) endpoint_id: String,
    pub(crate) now_millis: u64,
}

pub(crate) struct CrawlerRequestSpec {
    pub(crate) endpoints: Vec<CrawlerEndpointRequest>,
    pub(crate) discovery: DiscoveryMode,
    pub(crate) observed_at_millis: u64,
    pub(crate) previous_items: Vec<FeedItem>,
    pub(crate) retain_source_items: bool,
    pub(crate) cached_source_ids: BTreeSet<String>,
    pub(crate) refresh_scope: Option<Arc<CrawlerRefreshScope>>,
    pub(crate) discovery_ids: Option<siftivra_crawler::HackerNewsStoryIds>,
}

/// Candidate response state. The UI accepts it only with a complete, current Feed.
pub(crate) struct CrawlerAcceptedState {
    pub(crate) scope: Arc<CrawlerRefreshScope>,
    pub(crate) endpoints: Vec<CrawlerEndpointRequest>,
    pub(crate) discovery_ids: Option<siftivra_crawler::HackerNewsStoryIds>,
}

pub(crate) struct CrawlRequest {
    pub(crate) ticket: Ticket,
    /// Identifies the batch result, independently of each endpoint request.
    pub(crate) request_id: CrawlerRequestId,
    pub(crate) endpoint_request_ids: Vec<CrawlerRequestId>,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) spec: CrawlerRequestSpec,
}

/// A scheduled refresh can stop before the remaining source requests are sent.
pub(crate) enum CrawlerBatchError {
    NotDue {
        retry_at_millis: u64,
        now_millis: u64,
    },
    Failed(String),
}

impl From<String> for CrawlerBatchError {
    fn from(error: String) -> Self {
        Self::Failed(error)
    }
}

/// Runs endpoints in order and returns one result for the whole refresh.
pub(crate) fn execute_request(
    request: &mut CrawlRequest,
) -> Result<RemoteFeedResult, CrawlerBatchError> {
    let spec = &mut request.spec;
    if spec.discovery == DiscoveryMode::MixedHackerNews {
        return crate::crawler_hackernews_discovery::execute_mixed(request);
    }
    if spec.discovery == DiscoveryMode::HackerNews {
        return crate::crawler_hackernews_discovery::execute_discovery(
            &mut spec.endpoints,
            &request.endpoint_request_ids,
            &request.cancelled,
            spec.observed_at_millis,
            &mut spec.discovery_ids,
        );
    }
    if spec.refresh_scope.is_some() {
        return scoped::execute(request);
    }
    let previous_items = std::mem::take(&mut spec.previous_items);
    let mut items = Vec::new();
    let mut source_counts = std::collections::BTreeMap::new();
    for endpoint in &spec.endpoints {
        *source_counts
            .entry(endpoint.source_id.clone())
            .or_insert(0usize) += 1;
    }
    for (endpoint, endpoint_request_id) in spec
        .endpoints
        .iter_mut()
        .zip(request.endpoint_request_ids.iter().copied())
    {
        if request.cancelled.load(Ordering::Acquire) {
            return Err("crawler batch cancelled".to_owned().into());
        }
        let source_id = &endpoint.source_id;
        let outcome = match endpoint.runtime.run_once(
            source_id,
            &endpoint.endpoint_id,
            endpoint.now_millis,
            Some(endpoint_request_id),
            None,
        ) {
            Ok(outcome) => outcome,
            Err(siftivra_crawler_transport::RuntimeError::Scheduler(
                siftivra_crawler::SchedulerError::NotDue {
                    next_allowed_at_millis,
                },
            )) if spec.refresh_scope.is_some() => {
                return Err(CrawlerBatchError::NotDue {
                    retry_at_millis: next_allowed_at_millis,
                    now_millis: endpoint.now_millis,
                });
            }
            Err(error) => {
                return Ok(failed_batch(
                    previous_items,
                    Some(source_id),
                    "CRAWLER_RUNTIME_ERROR",
                    error.to_string(),
                ));
            }
        };
        // Fixture refresh recreates the runtime, but the desktop owns a separate
        // source snapshot (possibly empty). Never seed HTTP validators from it.
        // Keep the ambiguity and missing-snapshot checks below for that path.
        let outcome = match outcome {
            siftivra_crawler::CrawlerOutcome::InvalidResponse {
                reason: siftivra_crawler::ResponseRejection::MissingCachedBatch,
            } if spec.retain_source_items => siftivra_crawler::CrawlerOutcome::NotModified {
                retained_batch: None,
            },
            other => other,
        };
        if matches!(
            outcome,
            siftivra_crawler::CrawlerOutcome::NotModified { .. }
        ) && source_counts[source_id] > 1
        {
            return Ok(failed_batch(
                previous_items,
                Some(source_id),
                "CRAWLER_AMBIGUOUS_NOT_MODIFIED",
                "Cannot identify the previous items of this source endpoint".to_owned(),
            ));
        }
        if matches!(
            outcome,
            siftivra_crawler::CrawlerOutcome::NotModified { .. }
        ) && spec.retain_source_items
            && !spec.cached_source_ids.contains(source_id)
        {
            return Ok(failed_batch(
                previous_items,
                Some(source_id),
                "CRAWLER_NOT_MODIFIED_WITHOUT_SNAPSHOT",
                "No previous snapshot exists for this source".to_owned(),
            ));
        }
        let previous_source_items = previous_items
            .iter()
            .filter(|item| item.source_ids.contains(source_id))
            .cloned()
            .collect::<Vec<_>>();
        match outcome_to_feed_result(&outcome, &previous_source_items, spec.observed_at_millis) {
            Ok(
                RemoteFeedResult::Complete(source_items) | RemoteFeedResult::Stale(source_items),
            ) => {
                items.extend(source_items);
            }
            Ok(RemoteFeedResult::Degraded(mut degraded)) => {
                degraded.items = previous_items;
                for error in &mut degraded.errors {
                    error.source_id.get_or_insert_with(|| source_id.clone());
                }
                degraded.omitted_source_ids = vec![source_id.clone()];
                return Ok(RemoteFeedResult::Degraded(degraded));
            }
            Err(error) => {
                return Ok(failed_batch(
                    previous_items,
                    Some(source_id),
                    "CRAWLER_CONTRACT_INVALID",
                    error,
                ));
            }
        }
    }
    match project_items_to_feed(items.clone(), "crawler-worker-batch", "crawler batch") {
        Ok(_) if spec.retain_source_items => Ok(RemoteFeedResult::Complete(items)),
        Ok(items) => Ok(RemoteFeedResult::Complete(items)),
        Err(error) => Ok(failed_batch(
            previous_items,
            None,
            "CRAWLER_BATCH_INVALID",
            error,
        )),
    }
}

fn failed_batch(
    previous_items: Vec<FeedItem>,
    source_id: Option<&str>,
    code: &str,
    message: String,
) -> RemoteFeedResult {
    RemoteFeedResult::Degraded(RemoteDegradedState {
        items: previous_items,
        errors: vec![RemoteErrorDetail {
            code: Some(code.to_owned()),
            source_id: source_id.map(str::to_owned),
            message,
        }],
        omitted_source_ids: source_id.into_iter().map(str::to_owned).collect(),
        selected_aliases: Default::default(),
        diagnostic_page: 0,
    })
}
