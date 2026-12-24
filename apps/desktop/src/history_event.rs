use std::collections::BTreeMap;
use std::fmt;

use siftivra_api::{
    ArticleEventRequest, DecodeError, HistoryClient, HistoryClientError, UreqTransport,
};
use siftivra_contract::{ArticleEventResponse, ArticleSearchItem, HistoryValidationError};
use siftivra_core::feed::FeedItem;

use crate::feed::REMOTE_HISTORY_EVENT_REQUEST_ID;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HistoryEventLoadError {
    IdentityChanged,
    Request(String),
}

impl fmt::Display for HistoryEventLoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IdentityChanged => {
                formatter.write_str("history event identity changed. Reload the event.")
            }
            Self::Request(error) => formatter.write_str(error),
        }
    }
}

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
) -> Result<ArticleEventResponse, HistoryEventLoadError> {
    let mut client = HistoryClient::new(base_url, transport.clone()).map_err(|error| {
        HistoryEventLoadError::Request(format!("history event client setup failed: {error}"))
    })?;
    client
        .event(REMOTE_HISTORY_EVENT_REQUEST_ID, request)
        .map_err(map_history_event_error)
}

fn map_history_event_error(error: HistoryClientError) -> HistoryEventLoadError {
    match error {
        HistoryClientError::Decode(DecodeError::HistoryContractViolation {
            error: HistoryValidationError::IdentityChanged,
            ..
        }) => HistoryEventLoadError::IdentityChanged,
        error => HistoryEventLoadError::Request(format!("history event request failed: {error}")),
    }
}
