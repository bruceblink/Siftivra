//! Runs a synthetic batch using each endpoint's own accepted response state.

use std::sync::atomic::{AtomicBool, Ordering};

use siftivra_core::feed::FeedItem;
use siftivra_crawler::CrawlerOutcome;
use siftivra_crawler_transport::{CrawlerRequestId, RuntimeError};

use super::{
    CrawlRequest, CrawlerBatchError, CrawlerEndpointRequest, failed_batch, outcome_to_feed_result,
};
use crate::crawler_projection::project_items_to_feed;
use crate::remote_feed_result::RemoteFeedResult;

pub(super) fn execute(request: &mut CrawlRequest) -> Result<RemoteFeedResult, CrawlerBatchError> {
    let spec = &mut request.spec;
    let previous = std::mem::take(&mut spec.previous_items);
    execute_endpoints(
        &mut spec.endpoints,
        &request.endpoint_request_ids,
        &request.cancelled,
        spec.observed_at_millis,
        &previous,
    )
}

/// Runs only the supplied endpoints. Failures retain the complete prior Feed.
pub(crate) fn execute_endpoints(
    endpoints: &mut [CrawlerEndpointRequest],
    request_ids: &[CrawlerRequestId],
    cancelled: &AtomicBool,
    observed_at_millis: u64,
    previous: &[FeedItem],
) -> Result<RemoteFeedResult, CrawlerBatchError> {
    let mut items = Vec::new();
    for (endpoint, request_id) in endpoints.iter_mut().zip(request_ids.iter().copied()) {
        if cancelled.load(Ordering::Acquire) {
            return Err(CrawlerBatchError::Failed("crawler batch cancelled".into()));
        }
        let outcome = match endpoint.runtime.run_once(
            &endpoint.source_id,
            &endpoint.endpoint_id,
            endpoint.now_millis,
            Some(request_id),
            None,
        ) {
            Ok(outcome) => outcome,
            Err(RuntimeError::Scheduler(siftivra_crawler::SchedulerError::NotDue {
                next_allowed_at_millis,
            })) => {
                return Err(CrawlerBatchError::NotDue {
                    retry_at_millis: next_allowed_at_millis,
                    now_millis: endpoint.now_millis,
                });
            }
            Err(error) => {
                return Ok(failed_batch(
                    previous.to_vec(),
                    Some(&endpoint.source_id),
                    "CRAWLER_RUNTIME_ERROR",
                    error.to_string(),
                ));
            }
        };
        // A retained batch belongs to this exact endpoint, including an
        // accepted empty batch. Source-level rows may combine several endpoints.
        let mapped = match &outcome {
            CrawlerOutcome::NotModified {
                retained_batch: Some(batch),
            } => outcome_to_feed_result(
                &CrawlerOutcome::Parsed {
                    batch: batch.clone(),
                },
                &[],
                observed_at_millis,
            ),
            CrawlerOutcome::NotModified {
                retained_batch: None,
            } => {
                return Ok(failed_batch(
                    previous.to_vec(),
                    Some(&endpoint.source_id),
                    "CRAWLER_NOT_MODIFIED_WITHOUT_SNAPSHOT",
                    "No previous snapshot exists for this endpoint".into(),
                ));
            }
            _ => outcome_to_feed_result(&outcome, &[], observed_at_millis),
        };
        match mapped {
            Ok(RemoteFeedResult::Complete(rows) | RemoteFeedResult::Stale(rows)) => {
                items.extend(rows)
            }
            Ok(RemoteFeedResult::Degraded(mut degraded)) => {
                degraded.items = previous.to_vec();
                for error in &mut degraded.errors {
                    error
                        .source_id
                        .get_or_insert_with(|| endpoint.source_id.clone());
                }
                degraded.omitted_source_ids = vec![endpoint.source_id.clone()];
                return Ok(RemoteFeedResult::Degraded(degraded));
            }
            Err(error) => {
                return Ok(failed_batch(
                    previous.to_vec(),
                    Some(&endpoint.source_id),
                    "CRAWLER_CONTRACT_INVALID",
                    error,
                ));
            }
        }
    }
    match project_items_to_feed(items.clone(), "crawler-worker-batch", "crawler batch") {
        Ok(_) => Ok(RemoteFeedResult::Complete(items)),
        Err(error) => Ok(failed_batch(
            previous.to_vec(),
            None,
            "CRAWLER_BATCH_INVALID",
            error,
        )),
    }
}
