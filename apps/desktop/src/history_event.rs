use std::collections::BTreeMap;
use std::fmt;

use siftivra_api::{
    ArticleEventRequest, DecodeError, HistoryClient, HistoryClientError, ResponseError,
    TransportError, UreqTransport,
};
use siftivra_contract::{
    ArticleEventPage, ArticleSearchItem, HistoryValidationError, MAX_ARTICLE_MILLISECONDS,
    normalize_history_since,
};
use siftivra_core::feed::FeedItem;

use crate::feed::{REMOTE_HISTORY_EVENT_REQUEST_ID, format_unix_millis};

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
    let published_at = display_published_at(item.published_at.as_ref());
    FeedItem::with_sources(
        item.article_key,
        item.title,
        item.canonical_url,
        published_at,
        item.source_ids,
    )
}

fn display_published_at(value: Option<&serde_json::Value>) -> String {
    let Some(value) = value else {
        return "unknown".to_owned();
    };
    // Indexed numeric values are canonical milliseconds; numeric strings use
    // the shared seconds-or-milliseconds compatibility rule.
    let milliseconds = match value {
        serde_json::Value::Number(number) => number
            .as_f64()
            .filter(|value| {
                value.is_finite() && (1.0..=MAX_ARTICLE_MILLISECONDS as f64).contains(value)
            })
            .map(|value| value.trunc() as u64),
        serde_json::Value::String(_) => {
            normalize_history_since(value).and_then(|normalized| normalized.as_u64())
        }
        _ => None,
    };
    milliseconds.map_or_else(
        || "unknown".to_owned(),
        |milliseconds| format_unix_millis(milliseconds).unwrap_or_else(|| milliseconds.to_string()),
    )
}

pub(crate) fn load_remote_history_event_with_transport(
    base_url: &str,
    request: &ArticleEventRequest,
    transport: &mut UreqTransport,
) -> Result<ArticleEventPage, HistoryEventLoadError> {
    let mut client = HistoryClient::new(base_url, transport.clone()).map_err(|error| {
        HistoryEventLoadError::Request(format!("history event client setup failed: {error}"))
    })?;
    client
        .event_page(REMOTE_HISTORY_EVENT_REQUEST_ID, request)
        .map_err(map_history_event_error)
}

fn map_history_event_error(error: HistoryClientError) -> HistoryEventLoadError {
    match error {
        HistoryClientError::Decode(DecodeError::HistoryContractViolation {
            error: HistoryValidationError::IdentityChanged,
            ..
        }) => HistoryEventLoadError::IdentityChanged,
        HistoryClientError::Transport(TransportError::Response(
            retry @ ResponseError::RetryAfter { .. },
        )) => HistoryEventLoadError::Request(format!("history event request deferred: {retry}")),
        error => HistoryEventLoadError::Request(format!("history event request failed: {error}")),
    }
}

#[cfg(test)]
mod tests {
    use siftivra_contract::ArticleSearchItem;
    use siftivra_core::feed::{ApplyOutcome, Reducer, Scope, SourceResult};

    use super::history_items_with_events;

    fn article(
        article_key: &str,
        published_at: Option<serde_json::Value>,
        event_id: Option<&str>,
    ) -> ArticleSearchItem {
        ArticleSearchItem {
            article_key: article_key.to_owned(),
            canonical_url: format!("https://example.test/{article_key}"),
            title: article_key.to_owned(),
            published_at,
            event_id: event_id.map(str::to_owned),
            source_ids: vec!["test-source".to_owned()],
            item: siftivra_contract::NewsItem {
                id: serde_json::json!(article_key),
                title: article_key.to_owned(),
                url: format!("https://example.test/item/{article_key}"),
                mobile_url: None,
                pub_date: None,
                extra: None,
            },
            score: None,
        }
    }

    #[test]
    fn archive_times_display_numeric_milliseconds_and_normalized_strings() {
        let articles = vec![
            article(
                "early-milliseconds",
                Some(serde_json::json!(86_400_000)),
                None,
            ),
            article("seconds-string", Some(serde_json::json!("86400000")), None),
            article(
                "rfc3339",
                Some(serde_json::json!("2024-01-01T00:00:00-05:00")),
                None,
            ),
            article("malformed", Some(serde_json::json!("not a date")), None),
            article(
                "unavailable-display-year",
                Some(serde_json::json!(8_640_000_000_000_000_u64)),
                None,
            ),
        ];

        let (items, event_ids) = history_items_with_events(articles);
        let published_at = items
            .iter()
            .map(|item| (item.id.as_str(), item.published_at.as_str()))
            .collect::<std::collections::BTreeMap<_, _>>();

        assert_eq!(published_at["early-milliseconds"], "1970-01-02T00:00:00Z");
        assert_eq!(published_at["seconds-string"], "1972-09-27T00:00:00Z");
        assert_eq!(published_at["rfc3339"], "2024-01-01T05:00:00Z");
        assert_eq!(published_at["malformed"], "unknown");
        assert_eq!(published_at["unavailable-display-year"], "8640000000000000");
        assert!(event_ids.is_empty());
        assert!(
            items
                .iter()
                .all(|item| item.source_ids.contains("test-source"))
        );
    }

    #[test]
    fn archive_millisecond_and_rfc3339_rows_sort_by_the_same_instant() {
        let items = super::history_items(vec![
            article(
                "early-milliseconds",
                Some(serde_json::json!(63_072_000_000_u64)),
                Some("event-early"),
            ),
            article(
                "seconds-string",
                Some(serde_json::json!("63072000")),
                Some("event-seconds"),
            ),
            article(
                "newest-milliseconds",
                Some(serde_json::json!(1_800_000_000_000_u64)),
                Some("event-newest"),
            ),
            article(
                "beyond-display-range",
                Some(serde_json::json!(8_640_000_000_000_000_u64)),
                Some("event-beyond-display-range"),
            ),
            article(
                "middle-rfc3339",
                Some(serde_json::json!("2024-01-01T00:00:00Z")),
                Some("event-middle"),
            ),
            article(
                "unknown-date",
                Some(serde_json::json!("invalid")),
                Some("event-unknown"),
            ),
        ]);
        let mut reducer = Reducer::default();
        assert_eq!(
            reducer.apply(
                Scope::from("history-date-order"),
                SourceResult::complete(items)
            ),
            ApplyOutcome::Applied
        );
        let snapshot = reducer
            .snapshot(Scope::from("history-date-order"))
            .expect("validated History rows form a snapshot");

        assert_eq!(
            snapshot
                .items()
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            [
                "beyond-display-range",
                "newest-milliseconds",
                "middle-rfc3339",
                "early-milliseconds",
                "seconds-string",
                "unknown-date"
            ]
        );

        let source_items = vec![
            article(
                "event-row",
                Some(serde_json::json!("2024-01-01T00:00:00Z")),
                Some("event-registered"),
            ),
            article("plain-row", None, None),
        ];
        let (event_items, event_ids) = history_items_with_events(source_items);
        assert_eq!(event_items.len(), 2);
        assert_eq!(
            event_ids.get("event-row").map(String::as_str),
            Some("event-registered")
        );
        assert!(!event_ids.contains_key("plain-row"));
        assert_eq!(event_items[0].published_at, "2024-01-01T00:00:00Z");
        assert_eq!(event_items[1].published_at, "unknown");
        assert!(
            event_items
                .iter()
                .all(|item| item.source_ids.contains("test-source"))
        );
    }
}
