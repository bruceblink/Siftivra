//! Runs a bounded Hacker News discovery subgroup with independent source endpoints.

use std::collections::BTreeSet;
use std::sync::atomic::Ordering;

use siftivra_crawler::HACKERNEWS_SOURCE_ID;

use super::{MAX_MIXED_REGISTERED_ENDPOINTS, run};
use crate::crawler_batch::{CrawlRequest, CrawlerBatchError, MAX_ENDPOINTS_PER_REFRESH, scoped};
use crate::crawler_projection::project_items_to_feed;
use crate::remote_feed_result::RemoteFeedResult;

pub(crate) fn execute_mixed(
    request: &mut CrawlRequest,
) -> Result<RemoteFeedResult, CrawlerBatchError> {
    let spec = &mut request.spec;
    let count = spec.endpoints.len();
    let split = spec
        .endpoints
        .iter()
        .position(|endpoint| endpoint.source_id != HACKERNEWS_SOURCE_ID)
        .unwrap_or(count);
    let unique = spec
        .endpoints
        .iter()
        .map(|endpoint| (&endpoint.source_id, &endpoint.endpoint_id))
        .collect::<BTreeSet<_>>()
        .len();
    if count != request.endpoint_request_ids.len()
        || count > MAX_MIXED_REGISTERED_ENDPOINTS
        || unique != count
        || split == 0
        || split > run::MAX_ITEMS + 1
        || count - split > 4
        || spec.endpoints[split..]
            .iter()
            .any(|endpoint| endpoint.source_id == HACKERNEWS_SOURCE_ID)
    {
        return Err("invalid mixed discovery endpoint group".to_owned().into());
    }
    let other_count = count - split;
    let limit = (MAX_ENDPOINTS_PER_REFRESH - 1 - other_count).min(run::MAX_ITEMS);
    let (hn, others) = spec.endpoints.split_at_mut(split);
    let (hn_ids, other_ids) = request.endpoint_request_ids.split_at(split);
    // Check all fixed endpoints before discovery. Item intervals are checked
    // after topstories selects the actual IDs and before any item is started.
    for endpoint in others.iter() {
        run::check_due(endpoint)?;
    }
    let RemoteFeedResult::Complete(mut rows) = run::run_discovery(
        hn,
        hn_ids,
        &request.cancelled,
        spec.observed_at_millis,
        &mut spec.discovery_ids,
        HACKERNEWS_SOURCE_ID,
        limit,
    )?
    else {
        return Err("invalid Hacker News discovery result".to_owned().into());
    };
    let result = scoped::execute_endpoints(
        others,
        other_ids,
        &request.cancelled,
        spec.observed_at_millis,
        &spec.previous_items,
    )?;
    let RemoteFeedResult::Complete(other_rows) = result else {
        return Ok(result);
    };
    rows.extend(other_rows);
    if request.cancelled.load(Ordering::Acquire) {
        return Err("crawler batch cancelled".to_owned().into());
    }
    project_items_to_feed(rows.clone(), "crawler-mixed-batch", "crawler batch")
        .map_err(CrawlerBatchError::Failed)?;
    Ok(RemoteFeedResult::Complete(rows))
}
