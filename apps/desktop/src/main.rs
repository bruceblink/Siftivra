//! Offline Rune capability probe. No network, no installed-reader state.
#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, col, el, text};
use siftivra_api::{FixtureTransport, HttpRequest, HttpTransport, RequestId};
use siftivra_contract::SourceBatchResponse;
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_core::refresh::RefreshGate;

const FIXTURE_BATCH_JSON: &[u8] = br#"{
    "data": [{
        "id": "hackernews",
        "status": "success",
        "name": "Hacker News",
        "updatedTime": "2026-12-20T03:00:00Z",
        "items": [{
            "id": "fixture-rust-offline",
            "title": "How Rust makes offline apps reliable",
            "url": "https://example.test/articles/rust-offline",
            "pubDate": "2026-12-20T02:45:00Z"
        }]
    }],
    "meta": {
        "generatedAt": 1797735600000,
        "requestedSourceCount": 1,
        "resolvedSourceCount": 1,
        "partial": false,
        "omittedSourceIds": [],
        "itemCount": 1,
        "unfilteredItemCount": 1,
        "filters": {
            "sourceIds": ["hackernews"],
            "columns": [],
            "types": [],
            "limit": 20
        }
    },
    "errors": []
}"#;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
enum FeedStatus {
    #[default]
    Idle,
    Refreshed,
    Error(String),
}

impl FeedStatus {
    fn label(&self) -> String {
        match self {
            Self::Idle => "Offline fixture · no server connected".to_owned(),
            Self::Refreshed => "Local fixture refreshed.".to_owned(),
            Self::Error(error) => format!("Fixture error: {error}"),
        }
    }
}

fn wire_value_to_string(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(value) => value.clone(),
        value => value.to_string(),
    }
}

fn load_fixture_items() -> Result<Vec<FeedItem>, String> {
    let mut transport = FixtureTransport::new().batch(FIXTURE_BATCH_JSON);
    let request = HttpRequest::post(RequestId::new(1), transport.batch_url(), b"{}");
    let response = transport
        .send(request)
        .map_err(|error| format!("fixture request failed: {error}"))?;
    if !response.is_success() {
        return Err(format!("fixture request returned HTTP {}", response.status));
    }

    let batch = serde_json::from_slice::<SourceBatchResponse>(&response.body)
        .map_err(|error| format!("fixture response decode failed: {error}"))?;
    batch
        .validate()
        .map_err(|error| format!("fixture response invalid: {error:?}"))?;

    let items: Vec<_> = batch
        .data
        .into_iter()
        .flat_map(|source| {
            let source_id = source.id;
            source.items.into_iter().map(move |item| {
                let id = wire_value_to_string(&item.id);
                let published_at = item
                    .pub_date
                    .as_ref()
                    .map(wire_value_to_string)
                    .unwrap_or_default();
                FeedItem::new(id, item.title, item.url, published_at, source_id.clone())
            })
        })
        .collect();

    let scope = Scope::from("offline-fixture");
    let mut reducer = Reducer::default();
    if !matches!(
        reducer.apply(scope.clone(), SourceResult::complete(items)),
        ApplyOutcome::Applied
    ) {
        return Err("fixture feed reducer rejected the validated response".into());
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "fixture feed reducer produced no snapshot".into())
}

fn apply_fixture_result(
    previous_items: &[FeedItem],
    result: Result<Vec<FeedItem>, String>,
) -> (Vec<FeedItem>, FeedStatus) {
    match result {
        Ok(items) => (items, FeedStatus::Refreshed),
        Err(error) => (previous_items.to_vec(), FeedStatus::Error(error)),
    }
}

#[derive(Default)]
struct State {
    refresh: RefreshGate,
    refreshed: bool,
    feed_items: Vec<FeedItem>,
    status: FeedStatus,
}

impl State {
    fn refresh_fixture(&mut self) {
        if let Some(ticket) = self.refresh.start() {
            let result = load_fixture_items();
            if self.refresh.settle(ticket) {
                let (items, status) = apply_fixture_result(&self.feed_items, result);
                self.feed_items = items;
                self.refreshed = matches!(status, FeedStatus::Refreshed);
                self.status = status;
            }
        }
    }
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let status = state.status.label();
    let (title, source, published_at) = state
        .feed_items
        .first()
        .map(|item| {
            (
                item.title.as_str(),
                item.source_ids
                    .first()
                    .map(String::as_str)
                    .unwrap_or("unknown source"),
                item.published_at.as_str(),
            )
        })
        .unwrap_or(("No fixture items", "unknown source", "unknown time"));
    let button = el()
        .key("refresh")
        .role("button")
        .label("Refresh fixture")
        .focusable(true)
        .size(180.0, 44.0)
        .radius(8.0)
        .center()
        .fill(tok::accent(0, true))
        .on_press(|state: &mut State| state.refresh_fixture())
        .child(text("Refresh fixture"));
    col()
        .w_full()
        .h_full()
        .center()
        .gap(16.0)
        .fill(theme.bg)
        .child(text("Siftivra").font(type_::TITLE).color(theme.text))
        .child(text(status).key("status").color(theme.text))
        .child(text(title).key("feed-title").color(theme.text))
        .child(text(format!("Source: {source} · Time: {published_at}")).color(theme.text))
        .child(button)
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("refreshed", State::refresh_fixture)],
        ..AppSpec::new("Siftivra · prototype", (720.0, 480.0), State::default, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixture_refresh_changes_state() {
        let mut state = State::default();
        assert!(!state.refreshed);
        state.refresh_fixture();
        assert!(state.refreshed);
    }

    fn sample_item(id: &str) -> FeedItem {
        FeedItem::new(
            id,
            "Sample title",
            "https://example.test/sample",
            "2026-12-20T00:00:00Z",
            "sample-source",
        )
    }

    #[test]
    fn successful_fixture_result_replaces_items_and_sets_refreshed_status() {
        let previous = vec![sample_item("old")];
        let current = vec![sample_item("new")];
        let (items, status) = apply_fixture_result(&previous, Ok(current.clone()));

        assert_eq!(items, current);
        assert_eq!(status, FeedStatus::Refreshed);
    }

    #[test]
    fn invalid_fixture_result_retains_items_and_sets_error_status() {
        let previous = vec![sample_item("old")];
        let (items, status) = apply_fixture_result(&previous, Err("invalid response".into()));

        assert_eq!(items, previous);
        assert_eq!(status, FeedStatus::Error("invalid response".into()));
    }
}
