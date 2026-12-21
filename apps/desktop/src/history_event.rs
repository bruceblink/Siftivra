use std::collections::BTreeMap;

use siftivra_api::{ArticleEventRequest, HistoryClient, UreqTransport};
use siftivra_contract::{ArticleEventResponse, ArticleSearchItem};
use siftivra_core::feed::FeedItem;

use crate::feed::REMOTE_HISTORY_EVENT_REQUEST_ID;

pub(crate) fn history_items(items: Vec<ArticleSearchItem>) -> Vec<FeedItem> {
    items.into_iter().map(history_item).collect()
}

pub(crate) fn history_items_with_events(
    items: Vec<ArticleSearchItem>,
) -> (Vec<FeedItem>, BTreeMap<String, String>) {
    let mut event_ids = BTreeMap::new();
    let feed_items = items
        .iter()
        .map(|item| {
            if let Some(event_id) = &item.event_id {
                event_ids
                    .entry(item.article_key.clone())
                    .or_insert_with(|| event_id.clone());
            }
            history_item(item.clone())
        })
        .collect();
    (feed_items, event_ids)
}

fn history_item(item: ArticleSearchItem) -> FeedItem {
    let source_id = item
        .source_ids
        .first()
        .cloned()
        .unwrap_or_else(|| "history".to_owned());
    let published_at = item
        .published_at
        .map(|value| {
            value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string())
        })
        .unwrap_or_else(|| "unknown".to_owned());
    FeedItem::new(
        item.article_key,
        item.title,
        item.canonical_url,
        published_at,
        source_id,
    )
}

pub(crate) fn load_remote_history_event_with_transport(
    base_url: &str,
    request: &ArticleEventRequest,
    transport: &mut UreqTransport,
) -> Result<ArticleEventResponse, String> {
    let mut client = HistoryClient::new(base_url, transport.clone())
        .map_err(|error| format!("history event client setup failed: {error}"))?;
    client
        .event(REMOTE_HISTORY_EVENT_REQUEST_ID, request)
        .map_err(|error| format!("history event request failed: {error}"))
}

