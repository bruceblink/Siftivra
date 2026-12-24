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

/// One refresh can collect only this many endpoints on the worker.
pub(crate) const MAX_ENDPOINTS_PER_REFRESH: usize = 6;

#[derive(Clone)]
pub(crate) struct CrawlerEndpointRequest {
    pub(crate) runtime: CrawlerRuntime,
    pub(crate) source_id: String,
    pub(crate) endpoint_id: String,
    pub(crate) now_millis: u64,
}

pub(crate) struct CrawlerRequestSpec {
    pub(crate) endpoints: Vec<CrawlerEndpointRequest>,
    pub(crate) hackernews_discovery: bool,
    pub(crate) observed_at_millis: u64,
    pub(crate) previous_items: Vec<FeedItem>,
    pub(crate) retain_source_items: bool,
    pub(crate) cached_source_ids: BTreeSet<String>,
}

pub(crate) struct CrawlRequest {
    pub(crate) ticket: Ticket,
    /// Identifies the batch result, independently of each endpoint request.
    pub(crate) request_id: CrawlerRequestId,
    pub(crate) endpoint_request_ids: Vec<CrawlerRequestId>,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub(crate) spec: CrawlerRequestSpec,
}

/// Runs endpoints in order and returns one result for the whole refresh.
pub(crate) fn execute_request(request: CrawlRequest) -> Result<RemoteFeedResult, String> {
    let CrawlerRequestSpec {
        endpoints,
        hackernews_discovery,
        observed_at_millis,
        previous_items,
        retain_source_items,
        cached_source_ids,
    } = request.spec;
    if hackernews_discovery {
        return crate::crawler_hackernews_discovery::execute_discovery(
            endpoints,
            request.endpoint_request_ids,
            &request.cancelled,
            previous_items,
            observed_at_millis,
        );
    }
    let mut items = Vec::new();
    let mut source_counts = std::collections::BTreeMap::new();
    for endpoint in &endpoints {
        *source_counts
            .entry(endpoint.source_id.clone())
            .or_insert(0usize) += 1;
    }
    for (mut endpoint, endpoint_request_id) in
        endpoints.into_iter().zip(request.endpoint_request_ids)
    {
        if request.cancelled.load(Ordering::Acquire) {
            return Err("crawler batch cancelled".to_owned());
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
            Err(error) => {
                return Ok(failed_batch(
                    previous_items,
                    Some(source_id),
                    "CRAWLER_RUNTIME_ERROR",
                    error.to_string(),
                ));
            }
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
        ) && retain_source_items
            && !cached_source_ids.contains(source_id)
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
        match outcome_to_feed_result(&outcome, &previous_source_items, observed_at_millis) {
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
        Ok(_) if retain_source_items => Ok(RemoteFeedResult::Complete(items)),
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
