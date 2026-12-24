//! Runs a synthetic batch using each endpoint's own accepted response state.

use std::sync::atomic::Ordering;

use siftivra_crawler::CrawlerOutcome;
use siftivra_crawler_transport::RuntimeError;

use super::{CrawlRequest, CrawlerBatchError, failed_batch, outcome_to_feed_result};
use crate::crawler_projection::project_items_to_feed;
use crate::remote_feed_result::RemoteFeedResult;

pub(super) fn execute(request: &mut CrawlRequest) -> Result<RemoteFeedResult, CrawlerBatchError> {
    let spec = &mut request.spec;
    let previous = std::mem::take(&mut spec.previous_items);
    let mut items = Vec::new();
    for (endpoint, request_id) in spec
        .endpoints
        .iter_mut()
        .zip(request.endpoint_request_ids.iter().copied())
    {
        if request.cancelled.load(Ordering::Acquire) {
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
            Err(RuntimeError::Scheduler(siftivra_crawler::SchedulerError::NotDue { .. })) => {
                return Err(CrawlerBatchError::NotDue);
            }
            Err(error) => {
                return Ok(failed_batch(
                    previous,
                    Some(&endpoint.source_id),
                    "CRAWLER_RUNTIME_ERROR",
                    error.to_string(),
                ));
            }
        };
        // The retained batch belongs to this exact endpoint, including an
        // accepted empty batch. Source-level rows may combine several endpoints.
        let mapped = match &outcome {
            CrawlerOutcome::NotModified {
                retained_batch: Some(batch),
            } => outcome_to_feed_result(
                &CrawlerOutcome::Parsed {
                    batch: batch.clone(),
                },
                &[],
                spec.observed_at_millis,
            ),
            CrawlerOutcome::NotModified {
                retained_batch: None,
            } => {
                return Ok(failed_batch(
                    previous,
                    Some(&endpoint.source_id),
                    "CRAWLER_NOT_MODIFIED_WITHOUT_SNAPSHOT",
                    "No previous snapshot exists for this endpoint".into(),
                ));
            }
            _ => outcome_to_feed_result(&outcome, &[], spec.observed_at_millis),
        };
        match mapped {
            Ok(RemoteFeedResult::Complete(rows) | RemoteFeedResult::Stale(rows)) => {
                items.extend(rows)
            }
            Ok(RemoteFeedResult::Degraded(mut degraded)) => {
                degraded.items = previous;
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
                    previous,
                    Some(&endpoint.source_id),
                    "CRAWLER_CONTRACT_INVALID",
                    error,
                ));
            }
        }
    }
    match project_items_to_feed(items.clone(), "crawler-worker-batch", "crawler batch") {
        Ok(_) => Ok(RemoteFeedResult::Complete(items)),
        Err(error) => Ok(failed_batch(previous, None, "CRAWLER_BATCH_INVALID", error)),
    }
}
