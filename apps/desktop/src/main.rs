//! Offline Rune capability probe. No network, no installed-reader state.
#![forbid(unsafe_code)]

use rune::tok::{self, type_};
use rune::{
    AppSpec, Cx, El, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input,
};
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
    selected_item: Option<String>,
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
            selected_item: None,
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
                self.selected_item = self
                    .selected_item
                    .take()
                    .filter(|id| self.feed_items.iter().any(|item| item.id == *id));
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

/// Allows only the absolute HTTP(S) links that FeedItem validation accepts.
/// Direct or test-created FeedItem values still pass through this boundary
/// before they become links in the desktop UI.
fn safe_external_url(raw: &str) -> Option<&str> {
    let value = raw.trim();
    if value.is_empty()
        || value != raw
        || value
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
    {
        return None;
    }
    let (scheme, remainder) = value.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority_end = remainder.find(['/', '?', '#']).unwrap_or(remainder.len());
    let authority = &remainder[..authority_end];
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    if authority.starts_with('[') {
        let close = authority.find(']')?;
        let suffix = &authority[close + 1..];
        if !suffix.is_empty() {
            let port = suffix.strip_prefix(':')?;
            if port.is_empty() || port.parse::<u16>().is_err() {
                return None;
            }
        }
    } else {
        if authority.matches(':').count() > 1 {
            return None;
        }
        if let Some((host, port)) = authority.rsplit_once(':')
            && (host.is_empty() || port.is_empty() || port.parse::<u16>().is_err())
        {
            return None;
        }
    }
    Some(value)
}

fn next_selected_item(
    visible_items: &[&FeedItem],
    selected_id: Option<&str>,
    move_down: bool,
) -> Option<String> {
    if visible_items.is_empty() {
        return None;
    }
    let current_index =
        selected_id.and_then(|id| visible_items.iter().position(|item| item.id == id));
    let index = match (current_index, move_down) {
        (Some(index), true) => index.saturating_add(1).min(visible_items.len() - 1),
        (Some(index), false) => index.saturating_sub(1),
        (None, true) => 0,
        (None, false) => visible_items.len() - 1,
    };
    Some(visible_items[index].id.clone())
}

fn on_key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    let visible_items = filtered_items(
        &state.feed_items,
        &state.selected_source,
        &state.filter_text.text,
    );
    match &event.key {
        Key::Down | Key::Up => {
            let move_down = matches!(&event.key, Key::Down);
            state.selected_item =
                next_selected_item(&visible_items, state.selected_item.as_deref(), move_down);
            if let Some(item_id) = state.selected_item.as_deref() {
                tx.scroll_into_view_in("feed-items", format!("item-{item_id}"));
            }
            true
        }
        Key::Enter => {
            let Some(selected_id) = state.selected_item.as_deref() else {
                return false;
            };
            let Some(item) = visible_items
                .into_iter()
                .find(|item| item.id == selected_id)
            else {
                return false;
            };
            let Some(url) = safe_external_url(&item.url) else {
                return true;
            };
            let _ = tx.open_url(url);
            true
        }
        Key::Escape if state.selected_item.is_some() => {
            state.selected_item = None;
            true
        }
        _ => false,
    }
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
        let selected = state.selected_item.as_deref() == Some(item.id.as_str());
        let source_names = item
            .source_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(", ");
        let mut item_row = col()
            .key(format!("item-{}", item.id))
            .label(format!("Open article {}", item.title))
            .focusable(true)
            .focus_selected(selected)
            .w_full()
            .gap(4.0)
            .padding(10.0)
            .radius(6.0)
            .fill(if selected {
                tok::accent(0, true)
            } else {
                theme.card
            });
        if let Some(url) = safe_external_url(&item.url) {
            item_row = item_row.href(url.to_owned());
        }
        item_row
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
        on_key: Some(on_key),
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
    fn keyboard_selection_moves_through_visible_items_and_clamps() {
        let items = load_fixture_items().expect("fixture should decode and reduce");
        let visible = filtered_items(&items, ALL_SOURCES, "");

        assert_eq!(
            next_selected_item(&visible, None, true).as_deref(),
            Some(visible[0].id.as_str())
        );
        assert_eq!(
            next_selected_item(&visible, Some(visible[0].id.as_str()), true).as_deref(),
            Some(visible[1].id.as_str())
        );
        assert_eq!(
            next_selected_item(&visible, Some(visible[0].id.as_str()), false).as_deref(),
            Some(visible[0].id.as_str())
        );
        assert_eq!(
            next_selected_item(&visible, Some(visible[3].id.as_str()), true).as_deref(),
            Some(visible[3].id.as_str())
        );
    }

    #[test]
    fn keyboard_handler_updates_selection_and_clears_with_escape() {
        let mut state = State::default();
        state.refresh_fixture();
        let mut tx = Tx::default();

        assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
        assert_eq!(state.selected_item.as_deref(), Some("fixture-rust-offline"));
        assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
        assert_eq!(state.selected_item.as_deref(), Some("fixture-cargo-lock"));
        assert!(on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));
        assert!(state.selected_item.is_none());
    }

    #[test]
    fn enter_requests_the_selected_safe_external_url() {
        let mut state = State::default();
        state.refresh_fixture();
        state.selected_item = Some("fixture-rust-offline".to_owned());
        let mut tx = Tx::default();

        assert!(on_key(&mut state, &KeyEvent::from(Key::Enter), &mut tx));
        let requests = tx.take_cold(|cold| &mut cold.open_urls);
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].url,
            "https://example.test/articles/rust-offline"
        );
    }

    #[test]
    fn safe_external_url_accepts_http_and_https_only() {
        assert_eq!(
            safe_external_url("https://example.test/articles/rust"),
            Some("https://example.test/articles/rust")
        );
        assert_eq!(
            safe_external_url("HTTP://example.test/articles/rust"),
            Some("HTTP://example.test/articles/rust")
        );
        for invalid in [
            "javascript:alert(1)",
            "file:///tmp/article",
            "https:///missing-host",
            "https://user@example.test/article",
            "https://example.test:bad/article",
            "https://example.test:/article",
            " https://example.test/article",
            "https://example.test/article\nnext",
        ] {
            assert_eq!(
                safe_external_url(invalid),
                None,
                "unexpectedly accepted {invalid:?}"
            );
        }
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
