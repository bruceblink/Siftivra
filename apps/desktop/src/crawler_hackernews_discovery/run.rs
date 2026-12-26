use std::sync::atomic::{AtomicBool, Ordering};

use siftivra_crawler::{
    CrawlLimits, CrawlerOutcome, HackerNewsEndpoint, HackerNewsRequestPlan, HackerNewsStoryIds,
};
use siftivra_crawler_transport::CrawlerRequestId;

use crate::crawler_batch::{CrawlerBatchError, CrawlerEndpointRequest};
use crate::crawler_outcome::outcome_to_feed_result;
use crate::crawler_projection::project_items_to_feed;
use crate::remote_feed_result::RemoteFeedResult;

use super::{MAX_REGISTERED_ENDPOINTS, SOURCE};

// One discovery request plus at most five approved item requests per batch.
pub(super) const MAX_ITEMS: usize = 5;

pub(crate) fn execute_discovery(
    endpoints: &mut [CrawlerEndpointRequest],
    request_ids: &[CrawlerRequestId],
    cancelled: &AtomicBool,
    observed_at_millis: u64,
    accepted_ids: &mut Option<HackerNewsStoryIds>,
) -> Result<RemoteFeedResult, CrawlerBatchError> {
    if endpoints.len() != request_ids.len() || endpoints.len() > MAX_REGISTERED_ENDPOINTS {
        return Err("invalid synthetic discovery request count"
            .to_owned()
            .into());
    }
    run_discovery(
        endpoints,
        request_ids,
        cancelled,
        observed_at_millis,
        accepted_ids,
        SOURCE,
        MAX_ITEMS,
    )
}

pub(super) fn run_discovery(
    endpoints: &mut [CrawlerEndpointRequest],
    request_ids: &[CrawlerRequestId],
    cancelled: &AtomicBool,
    observed_at_millis: u64,
    accepted_ids: &mut Option<HackerNewsStoryIds>,
    source: &str,
    max_items: usize,
) -> Result<RemoteFeedResult, CrawlerBatchError> {
    let (discovery, items) = endpoints
        .split_first_mut()
        .ok_or_else(|| CrawlerBatchError::Failed("missing topstories endpoint".to_owned()))?;
    if discovery.source_id != source || discovery.endpoint_id != "topstories" {
        return Err("invalid synthetic topstories endpoint".to_owned().into());
    }
    check_cancelled(cancelled)?;
    check_due(discovery)?;
    let story_ids = discovery
        .runtime
        .run_hackernews_story_ids_with_snapshot(
            &discovery.source_id,
            &discovery.endpoint_id,
            discovery.now_millis,
            Some(request_ids[0]),
            accepted_ids.as_ref(),
        )
        .map_err(|error| {
            CrawlerBatchError::Failed(format!("Hacker News discovery failed: {error}"))
        })?
        .map_err(|outcome| {
            CrawlerBatchError::Failed(format!("Hacker News discovery rejected: {outcome:?}"))
        })?;
    check_cancelled(cancelled)?;
    let selected = select_items(items, &story_ids, source, max_items)?;
    // Discovery can change the selection. Check every selected endpoint before
    // starting any item request, so a not-due endpoint cannot split the batch.
    let blocked_until = selected
        .iter()
        .filter_map(|&index| {
            let item = &items[index];
            item.runtime
                .next_allowed_at_millis(&item.source_id, &item.endpoint_id)
                .filter(|&next| item.now_millis < next)
        })
        .max();
    if let Some(blocked_until) = blocked_until {
        // The next attempt must discover the stories again. Its reservation
        // also applies even though no selected item request was started.
        let discovery_until = discovery
            .runtime
            .next_allowed_at_millis(&discovery.source_id, &discovery.endpoint_id)
            .unwrap_or(discovery.now_millis);
        return Err(CrawlerBatchError::NotDue {
            retry_at_millis: blocked_until.max(discovery_until),
            now_millis: discovery.now_millis,
        });
    }
    let mut rows = Vec::new();
    for index in selected {
        check_cancelled(cancelled)?;
        let request = &mut items[index];
        let id = request
            .endpoint_id
            .strip_prefix("item-")
            .expect("selected item ID");
        let outcome = request
            .runtime
            .run_once(
                &request.source_id,
                &request.endpoint_id,
                request.now_millis,
                Some(request_ids[index + 1]),
                None,
            )
            .map_err(|error| {
                CrawlerBatchError::Failed(format!("Hacker News item request failed: {error}"))
            })?;
        check_cancelled(cancelled)?;
        let batch = match &outcome {
            CrawlerOutcome::Parsed { batch } => batch,
            CrawlerOutcome::NotModified {
                retained_batch: Some(batch),
            } => batch,
            _ => return Err(format!("Hacker News item {id} rejected: {outcome:?}").into()),
        };
        if batch.items.len() != 1 || batch.items[0].id() != id {
            return Err(format!("Hacker News item {id} did not match its response").into());
        }
        let parsed = CrawlerOutcome::Parsed {
            batch: batch.clone(),
        };
        let RemoteFeedResult::Complete(mut source_items) =
            outcome_to_feed_result(&parsed, &[], observed_at_millis)?
        else {
            return Err("Hacker News item failed contract projection"
                .to_owned()
                .into());
        };
        rows.append(&mut source_items);
    }
    check_cancelled(cancelled)?;
    let rows = project_items_to_feed(
        rows,
        "synthetic-hackernews-discovery",
        "Hacker News discovery",
    )?;
    // The UI accepts this candidate together with endpoint runtimes only after
    // the complete result passes its ticket and installation checks.
    *accepted_ids = Some(story_ids);
    Ok(RemoteFeedResult::Complete(rows))
}

fn select_items(
    endpoints: &[CrawlerEndpointRequest],
    story_ids: &HackerNewsStoryIds,
    source: &str,
    max_items: usize,
) -> Result<Vec<usize>, CrawlerBatchError> {
    let plan = HackerNewsRequestPlan::from_story_ids(story_ids, CrawlLimits::default().max_items)
        .map_err(|error| {
        CrawlerBatchError::Failed(format!("Hacker News request plan failed: {error}"))
    })?;
    plan.item_endpoints
        .into_iter()
        .take(max_items)
        .map(|endpoint| {
            let HackerNewsEndpoint::Item { id } = endpoint else {
                return Err(CrawlerBatchError::Failed(
                    "invalid Hacker News item plan".into(),
                ));
            };
            endpoints
                .iter()
                .position(|request| {
                    request.source_id == source && request.endpoint_id == format!("item-{id}")
                })
                .ok_or_else(|| {
                    CrawlerBatchError::Failed(
                        "Hacker News item is not approved for this synthetic scene".into(),
                    )
                })
        })
        .collect()
}

pub(super) fn check_due(request: &CrawlerEndpointRequest) -> Result<(), CrawlerBatchError> {
    if let Some(next) = request
        .runtime
        .next_allowed_at_millis(&request.source_id, &request.endpoint_id)
        && request.now_millis < next
    {
        Err(CrawlerBatchError::NotDue {
            retry_at_millis: next,
            now_millis: request.now_millis,
        })
    } else {
        Ok(())
    }
}

fn check_cancelled(cancelled: &AtomicBool) -> Result<(), CrawlerBatchError> {
    if cancelled.load(Ordering::Acquire) {
        Err(CrawlerBatchError::Failed(
            "crawler batch cancelled".to_owned(),
        ))
    } else {
        Ok(())
    }
}
