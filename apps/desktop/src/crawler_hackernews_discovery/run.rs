use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use siftivra_core::feed::FeedItem;
use siftivra_crawler::{CrawlLimits, CrawlerOutcome, HackerNewsEndpoint, HackerNewsRequestPlan};
use siftivra_crawler_transport::CrawlerRequestId;

use crate::crawler_batch::CrawlerEndpointRequest;
use crate::crawler_outcome::outcome_to_feed_result;
use crate::crawler_projection::project_items_to_feed;
use crate::remote_feed_result::RemoteFeedResult;

use super::{MAX_REGISTERED_ENDPOINTS, SOURCE};

// One discovery request plus at most five approved item requests per batch.
const MAX_ITEMS: usize = 5;

pub(crate) fn execute_discovery(
    endpoints: Vec<CrawlerEndpointRequest>,
    request_ids: Vec<CrawlerRequestId>,
    cancelled: &AtomicBool,
    previous_items: Vec<FeedItem>,
    observed_at_millis: u64,
) -> Result<RemoteFeedResult, String> {
    if endpoints.len() != request_ids.len() || endpoints.len() > MAX_REGISTERED_ENDPOINTS {
        return Err("invalid synthetic discovery request count".to_owned());
    }
    let mut endpoints = endpoints.into_iter().zip(request_ids);
    let (mut discovery, discovery_id) = endpoints.next().ok_or("missing topstories endpoint")?;
    if discovery.source_id != SOURCE || discovery.endpoint_id != "topstories" {
        return Err("invalid synthetic topstories endpoint".to_owned());
    }
    check_cancelled(cancelled)?;
    let story_ids = discovery
        .runtime
        .run_hackernews_story_ids_once(
            &discovery.source_id,
            &discovery.endpoint_id,
            discovery.now_millis,
            Some(discovery_id),
        )
        .map_err(|error| format!("Hacker News discovery failed: {error}"))?
        .map_err(|outcome| format!("Hacker News discovery rejected: {outcome:?}"))?;
    check_cancelled(cancelled)?;
    let plan = HackerNewsRequestPlan::from_story_ids(&story_ids, CrawlLimits::default().max_items)
        .map_err(|error| format!("Hacker News request plan failed: {error}"))?;
    let mut approved: BTreeMap<_, _> = endpoints
        .map(|(endpoint, id)| (endpoint.endpoint_id.clone(), (endpoint, id)))
        .collect();
    let mut requests = Vec::new();
    for endpoint in plan.item_endpoints.into_iter().take(MAX_ITEMS) {
        let HackerNewsEndpoint::Item { id } = endpoint else {
            return Err("invalid Hacker News item plan".to_owned());
        };
        let (request, request_id) = approved
            .remove(&format!("item-{id}"))
            .ok_or("Hacker News item is not approved for this synthetic scene")?;
        if request.source_id != SOURCE {
            return Err("invalid synthetic item source".to_owned());
        }
        requests.push((id, request, request_id));
    }
    let mut items = Vec::new();
    for (id, mut request, request_id) in requests {
        check_cancelled(cancelled)?;
        let outcome = request
            .runtime
            .run_once(
                &request.source_id,
                &request.endpoint_id,
                request.now_millis,
                Some(request_id),
                None,
            )
            .map_err(|error| format!("Hacker News item request failed: {error}"))?;
        check_cancelled(cancelled)?;
        let CrawlerOutcome::Parsed { batch } = &outcome else {
            return Err(format!("Hacker News item {id} rejected: {outcome:?}"));
        };
        if batch.items.len() != 1 || batch.items[0].id() != id.to_string() {
            return Err(format!("Hacker News item {id} did not match its response"));
        }
        let RemoteFeedResult::Complete(mut source_items) =
            outcome_to_feed_result(&outcome, &previous_items, observed_at_millis)?
        else {
            return Err("Hacker News item failed contract projection".to_owned());
        };
        items.append(&mut source_items);
    }
    check_cancelled(cancelled)?;
    let items = project_items_to_feed(
        items,
        "synthetic-hackernews-discovery",
        "Hacker News discovery",
    )?;
    Ok(RemoteFeedResult::Complete(items))
}

fn check_cancelled(cancelled: &AtomicBool) -> Result<(), String> {
    if cancelled.load(Ordering::Acquire) {
        Err("crawler batch cancelled".to_owned())
    } else {
        Ok(())
    }
}
