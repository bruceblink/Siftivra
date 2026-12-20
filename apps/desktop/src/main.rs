//! Offline Rune capability probe. No network, no installed-reader state.
#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{AppSpec, Cx, El, ScrollSpec, TextEdit, col, el, row, text, text_input};
use siftivra_api::{
    FixtureTransport, HttpRequest, HttpTransport, RequestId, UreqTransport, decode_batch,
};
use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_core::refresh::RefreshGate;

const ALL_SOURCES: &str = "all";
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
        }, {
            "id": "fixture-cargo-lock",
            "title": "Cargo lockfiles keep fixture tests deterministic",
            "url": "https://example.test/articles/cargo-lock",
            "pubDate": "2026-12-20T02:30:00Z"
        }]
    }, {
        "id": "rust-blog",
        "status": "success",
        "name": "Rust Blog",
        "updatedTime": "2026-12-20T03:01:00Z",
        "items": [{
            "id": "fixture-filter-composition",
            "title": "Traits make filters composable",
            "url": "https://example.test/articles/filter-composition",
            "pubDate": "2026-12-20T02:20:00Z"
        }, {
            "id": "fixture-gui-reading",
            "title": "A small GUI for offline reading",
            "url": "https://example.test/articles/gui-reading",
            "pubDate": "2026-12-20T02:10:00Z"
        }]
    }],
    "meta": {
        "generatedAt": 1797735600000,
        "requestedSourceCount": 2,
        "resolvedSourceCount": 2,
        "partial": false,
        "omittedSourceIds": [],
        "itemCount": 4,
        "unfilteredItemCount": 4,
        "filters": {
            "sourceIds": ["hackernews", "rust-blog"],
            "columns": [],
            "types": [],
            "limit": 20
        }
    },
    "errors": []
}"#;

#[derive(Clone, Debug, Eq, PartialEq)]
struct SourceOption {
    id: String,
    name: String,
}

fn fixture_sources() -> Vec<SourceOption> {
    vec![
        SourceOption {
            id: "hackernews".to_owned(),
            name: "Hacker News".to_owned(),
        },
        SourceOption {
            id: "rust-blog".to_owned(),
            name: "Rust Blog".to_owned(),
        },
    ]
}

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

fn load_fixture_items() -> Result<Vec<FeedItem>, String> {
    let mut transport = FixtureTransport::new().batch(FIXTURE_BATCH_JSON);
    let request = HttpRequest::post(RequestId::new(1), transport.batch_url(), b"{}");
    let response = transport
        .send(request)
        .map_err(|error| format!("fixture request failed: {error}"))?;
    let batch = decode_batch(response)
        .map_err(|error| format!("fixture response decode failed: {error}"))?;

    let items: Vec<_> = batch
        .data
        .into_iter()
        .flat_map(|source| {
            let source_id = source.id;
            source.items.into_iter().map(move |item| {
                let id = item
                    .id
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| item.id.to_string());
                let published_at = item
                    .pub_date
                    .as_ref()
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string())
                    })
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

/// Loads a validated feed from an explicitly selected LatestNews base URL.
///
/// The desktop defaults to [`load_fixture_items`]. Callers opt into this
/// helper only when they intentionally provide a remote base URL.
pub fn load_remote_items(base_url: &str) -> Result<Vec<FeedItem>, String> {
    let endpoint = format!("{}/api/v1/sources/batch", base_url.trim_end_matches('/'));
    let mut transport = UreqTransport::new();
    let request = HttpRequest::post(RequestId::new(1), endpoint, b"{}");
    let response = transport
        .send(request)
        .map_err(|error| format!("remote request failed: {error}"))?;
    let batch = decode_batch(response)
        .map_err(|error| format!("remote response decode failed: {error}"))?;

    let items: Vec<_> = batch
        .data
        .into_iter()
        .flat_map(|source| {
            let source_id = source.id;
            source.items.into_iter().map(move |item| {
                let id = item
                    .id
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| item.id.to_string());
                let published_at = item
                    .pub_date
                    .as_ref()
                    .map(|value| {
                        value
                            .as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| value.to_string())
                    })
                    .unwrap_or_default();
                FeedItem::new(id, item.title, item.url, published_at, source_id.clone())
            })
        })
        .collect();

    let scope = Scope::from("remote");
    let mut reducer = Reducer::default();
    if !matches!(
        reducer.apply(scope.clone(), SourceResult::complete(items)),
        ApplyOutcome::Applied
    ) {
        return Err("remote feed reducer rejected the validated response".into());
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "remote feed reducer produced no snapshot".into())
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

struct State {
    refresh: RefreshGate,
    refreshed: bool,
    feed_items: Vec<FeedItem>,
    status: FeedStatus,
    selected_source: String,
    filter_text: TextEdit,
    source_options: Vec<SourceOption>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            refresh: RefreshGate::default(),
            refreshed: false,
            feed_items: Vec::new(),
            status: FeedStatus::default(),
            selected_source: ALL_SOURCES.to_owned(),
            filter_text: TextEdit::default(),
            source_options: fixture_sources(),
        }
    }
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

    fn selected_source_name(&self) -> &str {
        if self.selected_source == ALL_SOURCES {
            return "All sources";
        }
        self.source_options
            .iter()
            .find(|source| source.id == self.selected_source)
            .map(|source| source.name.as_str())
            .unwrap_or(self.selected_source.as_str())
    }
}

fn filtered_items<'a>(
    items: &'a [FeedItem],
    selected_source: &str,
    filter_text: &str,
) -> Vec<&'a FeedItem> {
    let normalized_filter = filter_text.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            let source_matches =
                selected_source == ALL_SOURCES || item.source_ids.contains(selected_source);
            let title_matches = normalized_filter.is_empty()
                || item
                    .title
                    .to_lowercase()
                    .contains(normalized_filter.as_str());
            source_matches && title_matches
        })
        .collect()
}

fn source_button(source: &SourceOption, state: &State, theme: tok::Theme) -> El {
    let selected = state.selected_source == source.id;
    let source_id = source.id.clone();
    let label = source.name.clone();
    row()
        .key(format!("source-{}", source.id))
        .role("button")
        .label(format!("Select source {}", source.name))
        .focusable(true)
        .focus_selected(selected)
        .h(36.0)
        .px(12.0)
        .center_y()
        .radius(6.0)
        .fill(if selected {
            tok::accent(0, true)
        } else {
            theme.card
        })
        .on_press(move |state: &mut State| state.selected_source = source_id.clone())
        .child(text(label).color(theme.text))
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let theme = tok::theme(true);
    let visible_items = filtered_items(
        &state.feed_items,
        &state.selected_source,
        &state.filter_text.text,
    );
    let filter_label = if state.filter_text.text.trim().is_empty() {
        "none"
    } else {
        state.filter_text.text.trim()
    };
    let filter_status = format!(
        "Showing {} item(s) · Source: {} · Title filter: {filter_label}",
        visible_items.len(),
        state.selected_source_name(),
    );
    let source_buttons = std::iter::once(
        row()
            .key("source-all")
            .role("button")
            .label("Select all sources")
            .focusable(true)
            .focus_selected(state.selected_source == ALL_SOURCES)
            .h(36.0)
            .px(12.0)
            .center_y()
            .radius(6.0)
            .fill(if state.selected_source == ALL_SOURCES {
                tok::accent(0, true)
            } else {
                theme.card
            })
            .on_press(|state: &mut State| state.selected_source = ALL_SOURCES.to_owned())
            .child(text("All sources").color(theme.text)),
    )
    .chain(
        state
            .source_options
            .iter()
            .map(|source| source_button(source, state, theme)),
    );
    let item_rows = visible_items.iter().map(|item| {
        let source_names = item
            .source_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        col()
            .key(format!("item-{}", item.id))
            .w_full()
            .gap(4.0)
            .padding(10.0)
            .radius(6.0)
            .fill(theme.card)
            .child(text(item.title.clone()).color(theme.text))
            .child(
                text(format!(
                    "Source: {source_names} · Time: {}",
                    item.published_at
                ))
                .color(theme.text),
            )
    });
    let empty_state = (visible_items.is_empty()).then(|| {
        text("No items match this source and title filter.")
            .key("empty-state")
            .color(theme.text)
    });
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
        .padding(24.0)
        .gap(12.0)
        .fill(theme.bg)
        .child(text("Siftivra").font(type_::TITLE).color(theme.text))
        .child(text(state.status.label()).key("status").color(theme.text))
        .child(text("Sources").color(theme.text))
        .child(row().key("source-picker").gap(8.0).children(source_buttons))
        .child(
            text_input(&state.filter_text, tok::type_::BODY)
                .key("title-filter")
                .label("Filter by title")
                .placeholder("Filter titles", theme.text)
                .single_line()
                .w_full()
                .h(40.0)
                .on_edit(|state: &mut State| &mut state.filter_text),
        )
        .child(text(filter_status).key("filter-status").color(theme.text))
        .child(
            col()
                .key("feed-items")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(8.0)
                .scroll(ScrollSpec::default())
                .children(item_rows),
        )
        .children(empty_state)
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
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    use super::*;

    fn start_batch_fixture() -> (String, JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).expect("bind local batch fixture");
        let address = listener.local_addr().expect("batch fixture address");
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept batch request");
            let mut request = vec![0_u8; 8 * 1024];
            let request_len = stream.read(&mut request).expect("read batch request");
            request.truncate(request_len);

            let response_headers = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                FIXTURE_BATCH_JSON.len()
            );
            stream
                .write_all(response_headers.as_bytes())
                .expect("write batch response headers");
            stream
                .write_all(FIXTURE_BATCH_JSON)
                .expect("write batch response body");
            request
        });
        (format!("http://{address}"), worker)
    }

    #[test]
    fn fixture_refresh_changes_state() {
        let mut state = State::default();
        assert!(!state.refreshed);
        state.refresh_fixture();
        assert!(state.refreshed);
    }

    #[test]
    fn remote_loader_posts_batch_and_maps_feed_items() {
        let (base_url, worker) = start_batch_fixture();

        let items = load_remote_items(&base_url).expect("local remote fixture should load");
        let request = String::from_utf8(worker.join().expect("batch fixture worker"))
            .expect("batch request is valid UTF-8");

        assert!(
            request.starts_with("POST /api/v1/sources/batch HTTP/1.1"),
            "unexpected request: {request}"
        );
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].id, "fixture-rust-offline");
        assert_eq!(items[0].title, "How Rust makes offline apps reliable");
        assert!(items[0].source_ids.contains("hackernews"));
    }

    #[test]
    fn remote_loader_rejects_invalid_base_url_before_network_io() {
        let error = load_remote_items("file:///tmp/news").expect_err("file URL must be rejected");

        assert!(
            error.contains("unsupported HTTP URL"),
            "unexpected error: {error}"
        );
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

    #[test]
    fn selected_source_filters_fixture_items() {
        let items = load_fixture_items().expect("fixture should decode and reduce");
        let visible = filtered_items(&items, "rust-blog", "");

        assert_eq!(items.len(), 4);
        assert_eq!(visible.len(), 2);
        assert!(
            visible
                .iter()
                .all(|item| item.source_ids.contains("rust-blog"))
        );
    }

    #[test]
    fn title_filter_matches_case_insensitively() {
        let items = load_fixture_items().expect("fixture should decode and reduce");
        let visible = filtered_items(&items, ALL_SOURCES, "RUST");

        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "fixture-rust-offline");
    }

    #[test]
    fn source_and_title_filters_keep_empty_results_visible() {
        let items = load_fixture_items().expect("fixture should decode and reduce");
        let visible = filtered_items(&items, "rust-blog", "no matching title");

        assert!(visible.is_empty());
        assert_eq!(visible.len(), 0);
    }

    #[test]
    fn refresh_preserves_source_and_title_filter_state() {
        let mut state = State {
            selected_source: "rust-blog".to_owned(),
            filter_text: TextEdit::new("GUI"),
            ..State::default()
        };

        state.refresh_fixture();

        assert_eq!(state.selected_source, "rust-blog");
        assert_eq!(state.filter_text.text, "GUI");
        assert_eq!(
            filtered_items(
                &state.feed_items,
                &state.selected_source,
                &state.filter_text.text,
            )
            .len(),
            1
        );
    }
}
