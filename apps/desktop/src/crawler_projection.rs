//! Shared crawler batch projection for offline desktop scenes.

use std::collections::{BTreeMap, BTreeSet};

use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_crawler::{CrawlBatch, CrawlerOutcome};

use crate::crawler_outcome::outcome_to_feed_result;
use crate::remote_feed_result::RemoteFeedResult;

pub(crate) fn project_batches_to_feed(
    batches: &[CrawlBatch],
    observed_at_millis: u64,
    scope_name: &str,
    context: &str,
) -> Result<Vec<FeedItem>, String> {
    let mut items = Vec::new();
    for batch in batches {
        let outcome = CrawlerOutcome::Parsed {
            batch: batch.clone(),
        };
        let RemoteFeedResult::Complete(mut source_items) =
            outcome_to_feed_result(&outcome, &[], observed_at_millis)?
        else {
            return Err(format!("{context} produced a degraded source result"));
        };
        items.append(&mut source_items);
    }

    project_items_to_feed(items, scope_name, context)
}

/// Combines already validated source items into one atomic Feed snapshot.
pub(crate) fn project_items_to_feed(
    items: Vec<FeedItem>,
    scope_name: &str,
    context: &str,
) -> Result<Vec<FeedItem>, String> {
    let mut ids = BTreeMap::<&str, (&str, BTreeMap<&str, (&str, &str)>)>::new();
    for item in &items {
        let (url, sources) = ids
            .entry(&item.id)
            .or_insert_with(|| (&item.url, Default::default()));
        if *url != item.url {
            return Err(format!("{context} produced duplicate article IDs"));
        }
        for source in &item.source_ids {
            let metadata = (item.title.as_str(), item.published_at.as_str());
            if sources
                .insert(source.as_str(), metadata)
                .is_some_and(|old| old != metadata)
            {
                return Err(format!("{context} produced conflicting article metadata"));
            }
        }
    }

    // One source may return the same article from multiple endpoints.
    let mut seen = BTreeSet::new();
    let items: Vec<_> = items
        .iter()
        .filter(|item| {
            seen.insert((
                &item.id,
                &item.url,
                &item.title,
                &item.published_at,
                &item.source_ids,
            ))
        })
        .cloned()
        .collect();

    let scope = Scope::from(scope_name);
    let mut reducer = Reducer::default();
    if reducer.apply(scope.clone(), SourceResult::complete(items)) != ApplyOutcome::Applied {
        return Err(format!(
            "{context} feed reducer rejected the projected sources"
        ));
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| format!("{context} produced no feed snapshot"))
}
