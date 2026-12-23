use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) use crate::persistence_session::PersistenceState;
use rune::{TextEdit, Tx, Waker};
use siftivra_api::{HttpTransport, RequestId, UreqTransport};
use siftivra_contract::ArticleEventResponse;
use siftivra_core::archive::Request as ArchiveRequest;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::{ArticleKey, ReadingScope, ReadingStatus, ReadingStore};
use siftivra_core::refresh::{RefreshGate, Ticket};
use siftivra_core::virtual_feed::{RowKey, ScrollAnchor, VirtualFeedWindow};

use crate::crawler_all_sources::load_all_crawler_fixture_items;
use crate::crawler_catalog::{CrawlerSourceSummary, reviewed_sources};
use crate::crawler_fixture::load_mixed_language_fixture_items;
use crate::design_system::Appearance;
use crate::feed::{
    ALL_SOURCES, DEFAULT_HISTORY_QUERY, DEFAULT_REMOTE_SOURCE_ID, FeedStatus, HistorySearchResult,
    REMOTE_BASE_URL_ENV, REMOTE_FEED_REQUEST_ID, REMOTE_SOURCES_REQUEST_ID, SourceOption,
    apply_fixture_result, fixture_sources, load_fixture_items,
    load_remote_items_for_source_with_transport, load_remote_sources_with_transport,
    source_options_for_items, validate_remote_base_url,
};
use crate::history_persistence_worker;
use crate::reading_persistence_worker::{self, STORAGE_PATH_ENV};
use crate::remote_feed_result::RemoteFeedResult;

pub(crate) enum RemotePayload {
    Feed(Result<RemoteFeedResult, String>),
    Sources(Result<Vec<SourceOption>, String>),
    History(Result<HistorySearchResult, String>),
    HistoryEvent {
        request: ArchiveRequest,
        result: Result<ArticleEventResponse, String>,
    },
}

type RemoteMessage = (Ticket, RemotePayload);
type RemoteReceiver = Receiver<RemoteMessage>;
type SharedWaker = Arc<Mutex<Option<Waker>>>;

pub(crate) struct RemoteTransportControl {
    transport: UreqTransport,
    request_id: RequestId,
}

impl RemoteTransportControl {
    pub(crate) fn new(transport: UreqTransport, request_id: RequestId) -> Self {
        Self {
            transport,
            request_id,
        }
    }

    fn cancel_and_fence(&mut self) {
        self.transport.cancel(self.request_id);
        self.transport.fence(self.request_id);
    }

    #[cfg(test)]
    fn transport(&self) -> UreqTransport {
        self.transport.clone()
    }
}

pub(crate) const FEED_ROW_HEIGHT: f64 = 104.0;
pub(crate) const FEED_OVERSCAN_ROWS: usize = 2;
const MAX_PENDING_READING_OVERRIDES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Workspace {
    Feed,
    Discover,
    History,
    ReadingList,
    Hidden,
}

pub(crate) struct State {
    /// Dedicated offline component gallery mode. The default workbench keeps
    /// this false, so gallery rendering never starts business IO or changes
    /// feed/history state.
    pub(crate) gallery_mode: bool,
    /// Number of deterministic gallery activations. This is UI-only evidence
    /// state and never drives product workers or reading commands.
    pub(crate) gallery_action_count: u32,
    pub(crate) gallery_last_action: String,
    /// UI-only appearance state. It is not persisted and does not affect data
    /// scope, reading state, workers, or remote request authorization.
    pub(crate) appearance: Appearance,
    pub(crate) refresh: RefreshGate,
    pub(crate) refreshed: bool,
    pub(crate) feed_items: Vec<FeedItem>,
    pub(crate) status: FeedStatus,
    pub(crate) selected_source: String,
    pub(crate) selected_item: Option<String>,
    pub(crate) filter_text: TextEdit,
    pub(crate) history_query: TextEdit,
    pub(crate) remote_base_url: TextEdit,
    pub(crate) remote_result: Option<RemoteReceiver>,
    pub(crate) remote_waker: SharedWaker,
    #[cfg(test)]
    pub(crate) remote_control: Option<RemoteTransportControl>,
    #[cfg(not(test))]
    pub(crate) remote_control: Option<RemoteTransportControl>,
    pub(crate) source_options: Vec<crate::feed::SourceOption>,
    /// Sources with documented metadata review. This catalog is read-only;
    /// reviewed entries still require explicit approval before any crawler
    /// runtime can be created.
    pub(crate) crawler_catalog: &'static [CrawlerSourceSummary],
    pub(crate) feed_scroll_anchor: Option<ScrollAnchor>,
    /// Stable article identity for the row at `feed_scroll_anchor`.
    ///
    /// Rune reports a numeric offset, but filtering, insertion, deletion and
    /// reordering can change the row index. Keeping the article ID lets the
    /// software layer restore the same visible item when it remains in the
    /// next snapshot and choose a deterministic index fallback when it does
    /// not.
    pub(crate) feed_scroll_anchor_id: Option<String>,
    pub(crate) feed_scroll_offset: f64,
    pub(crate) feed_scroll_viewport_height: f64,
    pub(crate) feed_scroll_scope: String,
    pub(crate) workspace: Workspace,
    /// Session-only reading state. SQLite persistence is a later integration boundary.
    pub(crate) reading_scope: ReadingScope,
    pub(crate) reading_store: ReadingStore,
    pub(crate) reading_persistence: Option<reading_persistence_worker::Handle>,
    pub(crate) reading_persistence_error: Option<String>,
    pub(crate) reading_hydration_pending: bool,
    pub(crate) reading_pending_overrides: BTreeMap<String, ReadingStatus>,
    pub(crate) history_persistence: Option<history_persistence_worker::Handle>,
    pub(crate) history_persistence_error: Option<String>,
    pub(crate) history_persistence_enabled: bool,
    pub(crate) history_pending_snapshot: Option<crate::feed::HistorySnapshotWrite>,
    pub(crate) persistence_generation: u64,
    pub(crate) reading_persistence_stop_pending: bool,
    pub(crate) history_persistence_stop_pending: bool,
    pub(crate) persistence_state: PersistenceState,
    pub(crate) persistence_path: Option<std::path::PathBuf>,
    pub(crate) persistence_notify: Option<reading_persistence_worker::Notify>,
    pub(crate) reading_persistence_ready: bool,
    pub(crate) history_persistence_ready: bool,
    pub(crate) history_event_ids: BTreeMap<String, String>,
    pub(crate) history_event_session: Option<siftivra_core::archive::Session>,
    pub(crate) history_event_id: Option<String>,
    pub(crate) history_event_items: Vec<FeedItem>,
    pub(crate) history_event_error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        let reading_scope = ReadingScope::new("desktop", "local", "default")
            .expect("desktop reading scope is valid");
        Self {
            gallery_mode: false,
            gallery_action_count: 0,
            gallery_last_action: "No gallery action".to_owned(),
            appearance: Appearance::Dark,
            refresh: RefreshGate::default(),
            refreshed: false,
            feed_items: Vec::new(),
            status: FeedStatus::default(),
            selected_source: ALL_SOURCES.to_owned(),
            selected_item: None,
            filter_text: TextEdit::default(),
            history_query: TextEdit::new(DEFAULT_HISTORY_QUERY),
            remote_base_url: TextEdit::new(crate::feed::DEFAULT_REMOTE_BASE_URL),
            remote_result: None,
            remote_waker: Arc::new(Mutex::new(None)),
            remote_control: None,
            source_options: fixture_sources(),
            crawler_catalog: reviewed_sources(),
            feed_scroll_anchor: None,
            feed_scroll_anchor_id: None,
            feed_scroll_offset: 0.0,
            feed_scroll_viewport_height: FEED_ROW_HEIGHT,
            feed_scroll_scope: String::new(),
            workspace: Workspace::Feed,
            reading_scope,
            reading_store: ReadingStore::default(),
            reading_persistence: None,
            reading_persistence_error: None,
            reading_hydration_pending: false,
            reading_pending_overrides: BTreeMap::new(),
            history_persistence: None,
            history_persistence_error: None,
            history_persistence_enabled: false,
            history_pending_snapshot: None,
            persistence_generation: 0,
            reading_persistence_stop_pending: false,
            history_persistence_stop_pending: false,
            persistence_state: PersistenceState::SessionOnly,
            persistence_path: None,
            persistence_notify: None,
            reading_persistence_ready: false,
            history_persistence_ready: false,
            history_event_ids: BTreeMap::new(),
            history_event_session: None,
            history_event_id: None,
            history_event_items: Vec::new(),
            history_event_error: None,
        }
    }
}

impl State {
    pub(crate) fn record_gallery_activation(&mut self, key: &str) {
        self.gallery_action_count = self.gallery_action_count.saturating_add(1);
        self.gallery_last_action = key.to_owned();
    }

    pub(crate) fn toggle_appearance(&mut self) {
        self.appearance = self.appearance.toggled();
    }

    pub(crate) fn light_scene(state: &mut Self) {
        state.appearance = Appearance::Light;
        state.refresh_fixture();
    }

    pub(crate) fn reading_list_scene(state: &mut Self) {
        state.refresh_fixture();
        if let Some(item) = state.feed_items.first() {
            let article_id = item.id.clone();
            state.set_reading_status(&article_id, ReadingStatus::Saved);
        }
        state.set_workspace(Workspace::ReadingList);
    }

    pub(crate) fn hidden_scene(state: &mut Self) {
        state.refresh_fixture();
        if let Some(item) = state.feed_items.first() {
            let article_id = item.id.clone();
            state.set_reading_status(&article_id, ReadingStatus::Hidden);
        }
        state.set_workspace(Workspace::Hidden);
    }

    /// Loads the bounded crawler adapters into the Discover workspace.
    ///
    /// The scene uses synthetic parser fixtures and never starts transport or
    /// changes the default Feed workspace. It keeps the same reducer and
    /// selection path as the product feed so crawler/UI integration remains
    /// deterministic until a real source is explicitly approved.
    pub(crate) fn discover_fixture_scene(state: &mut Self) {
        state.discover_fixture();
    }

    pub(crate) fn discover_fixture(&mut self) {
        self.cancel_remote_refresh();
        self.set_workspace(Workspace::Discover);
        match load_all_crawler_fixture_items() {
            Ok(items) => {
                self.source_options = source_options_for_items(&items);
                self.feed_items = items;
                self.selected_source = ALL_SOURCES.to_owned();
                self.selected_item = self.feed_items.first().map(|item| item.id.clone());
                self.status = FeedStatus::Refreshed;
                self.refreshed = true;
                self.restore_feed_scroll_after_items_change();
                self.retain_selected_item();
            }
            Err(error) => {
                self.feed_items.clear();
                self.source_options.clear();
                self.selected_item = None;
                self.status = FeedStatus::Error(error);
                self.refreshed = false;
            }
        }
    }

    pub(crate) fn mixed_language_scene(state: &mut Self) {
        state.cancel_remote_refresh();
        match load_mixed_language_fixture_items() {
            Ok(items) => {
                state.source_options = source_options_for_items(&items);
                state.feed_items = items;
                state.selected_source = ALL_SOURCES.to_owned();
                state.selected_item = Some("fixture-mixed-language".to_owned());
                state.status = FeedStatus::Refreshed;
                state.refreshed = true;
            }
            Err(error) => {
                state.feed_items.clear();
                state.selected_item = None;
                state.status = FeedStatus::Error(error);
                state.refreshed = false;
            }
        }
        state.workspace = Workspace::Feed;
    }

    /// Loads the deterministic crawler fixture while exposing the cache as
    /// stale. The scene preserves the existing feed shape and never starts a
    /// network or persistence worker, so UI-025 can verify stale semantics
    /// independently from real cache clocks.
    pub(crate) fn stale_fixture_scene(state: &mut Self) {
        state.cancel_remote_refresh();
        match load_fixture_items() {
            Ok(items) => {
                state.source_options = fixture_sources();
                state.feed_items = items;
                state.selected_source = ALL_SOURCES.to_owned();
                state.refreshed = false;
                state.status = FeedStatus::Stale;
                state.restore_feed_scroll_after_items_change();
                state.retain_selected_item();
            }
            Err(error) => {
                state.status = FeedStatus::Error(error);
                state.refreshed = false;
            }
        }
        state.workspace = Workspace::Feed;
    }

    pub(crate) fn refresh_fixture(&mut self) {
        self.cancel_remote_refresh();
        if let Some(ticket) = self.refresh.start() {
            let result = load_fixture_items();
            if self.refresh.settle(ticket) {
                let (items, status) = apply_fixture_result(&self.feed_items, result);
                self.feed_items = items;
                self.refreshed = matches!(status, FeedStatus::Refreshed);
                self.status = status;
                if self.refreshed {
                    self.source_options = fixture_sources();
                    if self.selected_source != ALL_SOURCES
                        && !self
                            .source_options
                            .iter()
                            .any(|source| source.id == self.selected_source)
                    {
                        self.selected_source = ALL_SOURCES.to_owned();
                    }
                }
                self.restore_feed_scroll_after_items_change();
                self.retain_selected_item();
            }
        }
    }

    pub(crate) fn set_waker(&mut self, waker: Waker) {
        *self
            .remote_waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(waker.clone());
        if self.remote_result.is_some() {
            waker();
        }
    }

    /// Records the scroll anchor emitted by the actual Rune feed viewport.
    #[cfg(test)]
    pub(crate) fn record_feed_scroll(
        &mut self,
        total_rows: usize,
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
    ) {
        self.record_feed_scroll_inner(total_rows, scroll_offset, viewport_height, scope, None);
    }

    /// Records a scroll position with the visible article IDs available.
    ///
    /// A changed filter/source scope keeps the prior article anchor when that
    /// article survives the new result set. If it was removed, the old row
    /// index is clamped to the new set. This makes fallback deterministic and
    /// avoids restoring a numeric offset to an unrelated article.
    pub(crate) fn record_feed_scroll_for_items(
        &mut self,
        items: &[FeedItem],
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
    ) {
        self.record_feed_scroll_inner(
            items.len(),
            scroll_offset,
            viewport_height,
            scope,
            Some(items),
        );
    }

    fn record_feed_scroll_inner(
        &mut self,
        total_rows: usize,
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
        items: Option<&[FeedItem]>,
    ) {
        let scope_changed = !self.feed_scroll_scope.is_empty() && self.feed_scroll_scope != scope;
        let previous_anchor = self.feed_scroll_anchor;
        let previous_anchor_id = self.feed_scroll_anchor_id.clone();
        if self.feed_scroll_scope != scope {
            self.feed_scroll_scope = scope.to_owned();
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
        }
        let viewport_height = if viewport_height.is_finite() && viewport_height > 0.0 {
            viewport_height
        } else {
            FEED_ROW_HEIGHT
        };
        self.feed_scroll_viewport_height = viewport_height;
        let scroll_offset = if scope_changed {
            match (previous_anchor, items) {
                (Some(anchor), Some(items)) => VirtualFeedWindow::new(
                    total_rows,
                    FEED_ROW_HEIGHT,
                    viewport_height,
                    0.0,
                    FEED_OVERSCAN_ROWS,
                )
                .map(|window| {
                    let index = previous_anchor_id
                        .as_deref()
                        .and_then(|id| items.iter().position(|item| item.id == id))
                        .unwrap_or_else(|| anchor.row.index().min(total_rows.saturating_sub(1)));
                    window.restore_anchor(ScrollAnchor::new(
                        RowKey::new(index),
                        anchor.intra_row_offset,
                    ))
                })
                .unwrap_or(0.0),
                _ => 0.0,
            }
        } else {
            scroll_offset
        };
        let Some(window) = VirtualFeedWindow::new(
            total_rows,
            FEED_ROW_HEIGHT,
            viewport_height,
            scroll_offset,
            FEED_OVERSCAN_ROWS,
        ) else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
            return;
        };
        self.feed_scroll_offset = window.normalized_scroll_offset();
        self.feed_scroll_anchor = window.anchor();
        self.feed_scroll_anchor_id = self
            .feed_scroll_anchor
            .and_then(|anchor| items.and_then(|rows| rows.get(anchor.row.index())))
            .map(|item| item.id.clone());
    }

    /// Rebinds the stored anchor after a feed snapshot changes without
    /// changing the current filter scope. The article ID wins when present;
    /// an old row index is the deterministic fallback after deletion.
    pub(crate) fn restore_feed_scroll_after_items_change(&mut self) {
        let Some(anchor) = self.feed_scroll_anchor else {
            return;
        };
        let viewport_height = if self.feed_scroll_viewport_height.is_finite()
            && self.feed_scroll_viewport_height > 0.0
        {
            self.feed_scroll_viewport_height
        } else {
            FEED_ROW_HEIGHT
        };
        let Some(window) = VirtualFeedWindow::new(
            self.feed_items.len(),
            FEED_ROW_HEIGHT,
            viewport_height,
            0.0,
            FEED_OVERSCAN_ROWS,
        ) else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
            return;
        };
        let index = self
            .feed_scroll_anchor_id
            .as_deref()
            .and_then(|id| self.feed_items.iter().position(|item| item.id == id))
            .unwrap_or_else(|| {
                anchor
                    .row
                    .index()
                    .min(self.feed_items.len().saturating_sub(1))
            });
        let offset = window.restore_anchor(ScrollAnchor::new(
            RowKey::new(index),
            anchor.intra_row_offset,
        ));
        let remapped = VirtualFeedWindow::new(
            self.feed_items.len(),
            FEED_ROW_HEIGHT,
            viewport_height,
            offset,
            FEED_OVERSCAN_ROWS,
        )
        .and_then(|window| {
            let anchor = window.anchor()?;
            let article_id = self
                .feed_items
                .get(anchor.row.index())
                .map(|item| item.id.clone());
            Some((window.normalized_scroll_offset(), anchor, article_id))
        });
        if let Some((offset, anchor, article_id)) = remapped {
            self.feed_scroll_offset = offset;
            self.feed_scroll_anchor = Some(anchor);
            self.feed_scroll_anchor_id = article_id;
        } else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
        }
    }

    pub(crate) fn begin_remote_refresh(&mut self) {
        let source_id = if self.selected_source == ALL_SOURCES {
            DEFAULT_REMOTE_SOURCE_ID.to_owned()
        } else {
            self.selected_source.clone()
        };
        let mut transport = UreqTransport::new();
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_FEED_REQUEST_ID);
        self.begin_remote_refresh_with_control(
            move |base_url| {
                load_remote_items_for_source_with_transport(base_url, &source_id, &mut transport)
            },
            Some(control),
        );
    }

    #[cfg(test)]
    pub(crate) fn begin_remote_refresh_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&str) -> Result<Vec<FeedItem>, String> + Send + 'static,
    {
        self.begin_remote_refresh_with_control(
            move |base_url| loader(base_url).map(RemoteFeedResult::Complete),
            None,
        );
    }

    fn begin_remote_refresh_with_control<F>(
        &mut self,
        loader: F,
        control: Option<RemoteTransportControl>,
    ) where
        F: FnOnce(&str) -> Result<RemoteFeedResult, String> + Send + 'static,
    {
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.refresh.cancel();
                self.status = FeedStatus::RemoteError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::RemoteError("refresh sequence exhausted".into());
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.remote_result = Some(receiver);
        self.remote_control = control;
        self.status = FeedStatus::RemoteLoading;
        let waker = Arc::clone(&self.remote_waker);
        thread::spawn(move || {
            let result = loader(&base_url);
            let _ = sender.send((ticket, RemotePayload::Feed(result)));
            if let Some(waker) = waker.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                waker();
            }
        });
    }

    pub(crate) fn begin_source_discovery(&mut self) {
        let mut transport = UreqTransport::new();
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_SOURCES_REQUEST_ID);
        self.begin_source_discovery_with_control(
            move |base_url| load_remote_sources_with_transport(base_url, &mut transport),
            Some(control),
        );
    }

    #[cfg(test)]
    pub(crate) fn begin_source_discovery_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&str) -> Result<Vec<SourceOption>, String> + Send + 'static,
    {
        self.begin_source_discovery_with_control(loader, None);
    }

    fn begin_source_discovery_with_control<F>(
        &mut self,
        loader: F,
        control: Option<RemoteTransportControl>,
    ) where
        F: FnOnce(&str) -> Result<Vec<SourceOption>, String> + Send + 'static,
    {
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.refresh.cancel();
                self.status = FeedStatus::RemoteSourcesError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::RemoteSourcesError("refresh sequence exhausted".into());
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.remote_result = Some(receiver);
        self.remote_control = control;
        self.status = FeedStatus::RemoteSourcesLoading;
        let waker = Arc::clone(&self.remote_waker);
        thread::spawn(move || {
            let result = loader(&base_url);
            let _ = sender.send((ticket, RemotePayload::Sources(result)));
            if let Some(waker) = waker.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                waker();
            }
        });
    }

    pub(crate) fn apply_remote_result(&mut self, result: Result<RemoteFeedResult, String>) {
        match result {
            Ok(RemoteFeedResult::Complete(items)) => {
                self.feed_items = items;
                let previous_selection = self.selected_source.clone();
                let previous_sources = self.source_options.clone();
                let mut source_options = source_options_for_items(&self.feed_items);
                for source in &mut source_options {
                    if let Some(previous) = previous_sources
                        .iter()
                        .find(|previous| previous.id == source.id)
                    {
                        source.name = previous.name.clone();
                    }
                }
                self.source_options = source_options;
                self.selected_source = if previous_selection == ALL_SOURCES
                    || self
                        .source_options
                        .iter()
                        .any(|source| source.id == previous_selection)
                {
                    previous_selection
                } else {
                    ALL_SOURCES.to_owned()
                };
                self.refreshed = false;
                self.status = FeedStatus::RemoteRefreshed;
                self.restore_feed_scroll_after_items_change();
                self.retain_selected_item();
            }
            Ok(RemoteFeedResult::Degraded(degraded)) => {
                self.status = FeedStatus::RemoteDegraded(degraded);
            }
            Err(error) => {
                self.status = FeedStatus::RemoteError(error);
            }
        }
    }

    pub(crate) fn apply_remote_sources(&mut self, result: Result<Vec<SourceOption>, String>) {
        match result {
            Ok(source_options) => {
                let previous_selection = self.selected_source.clone();
                self.source_options = source_options;
                self.selected_source = self
                    .source_options
                    .iter()
                    .find(|source| source.id == previous_selection)
                    .map(|source| source.id.clone())
                    .or_else(|| self.source_options.first().map(|source| source.id.clone()))
                    .unwrap_or_else(|| ALL_SOURCES.to_owned());
                self.status = FeedStatus::RemoteSourcesRefreshed;
            }
            Err(error) => {
                self.status = FeedStatus::RemoteSourcesError(error);
            }
        }
    }

    pub(crate) fn poll_remote(&mut self) -> bool {
        let message = self
            .remote_result
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match message {
            Some(Ok((ticket, payload))) => {
                self.remote_result = None;
                if !self.refresh.settle(ticket) {
                    return false;
                }
                self.remote_control = None;
                match payload {
                    RemotePayload::Feed(result) => self.apply_remote_result(result),
                    RemotePayload::Sources(result) => self.apply_remote_sources(result),
                    RemotePayload::History(result) => self.apply_history_result(result),
                    RemotePayload::HistoryEvent { request, result } => {
                        self.apply_history_event_result(request, result)
                    }
                }
                true
            }
            Some(Err(TryRecvError::Empty)) => false,
            Some(Err(TryRecvError::Disconnected)) => {
                self.remote_result = None;
                self.remote_control = None;
                false
            }
            None => false,
        }
    }

    pub(crate) fn selected_source_name(&self) -> &str {
        if self.selected_source == ALL_SOURCES {
            return "All sources";
        }
        self.source_options
            .iter()
            .find(|source| source.id == self.selected_source)
            .map(|source| source.name.as_str())
            .unwrap_or(self.selected_source.as_str())
    }

    pub(crate) fn set_workspace(&mut self, workspace: Workspace) {
        let leaving_discover =
            self.workspace == Workspace::Discover && workspace == Workspace::Feed;
        if self.workspace != workspace {
            self.cancel_remote_refresh();
            self.workspace = workspace;
            self.selected_item = None;
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
            self.feed_scroll_viewport_height = FEED_ROW_HEIGHT;
            self.feed_scroll_scope.clear();
            if workspace != Workspace::History {
                self.history_event_session = None;
                self.history_event_id = None;
                self.history_event_items.clear();
                self.history_event_error = None;
            }
        }
        if leaving_discover {
            self.refresh_fixture();
        }
    }

    pub(crate) fn cancel_remote_refresh(&mut self) {
        self.refresh.cancel();
        self.remote_result = None;
        if let Some(mut control) = self.remote_control.take() {
            control.cancel_and_fence();
        }
    }

    #[cfg(test)]
    pub(crate) fn active_remote_transport(&self) -> Option<UreqTransport> {
        self.remote_control
            .as_ref()
            .map(RemoteTransportControl::transport)
    }

    pub(crate) fn reading_status(&self, article_id: &str) -> ReadingStatus {
        let Some(article) = ArticleKey::new(article_id.to_owned()) else {
            return ReadingStatus::Unread;
        };
        self.reading_store.status(&self.reading_scope, &article)
    }

    pub(crate) fn set_reading_status(&mut self, article_id: &str, status: ReadingStatus) -> bool {
        let Some(article) = ArticleKey::new(article_id.to_owned()) else {
            return false;
        };
        if self.reading_hydration_pending
            && !self.reading_pending_overrides.contains_key(article_id)
            && self.reading_pending_overrides.len() >= MAX_PENDING_READING_OVERRIDES
        {
            self.reading_persistence_error =
                Some("reading persistence hydration override limit reached".to_owned());
            return false;
        }
        if let Some(worker) = &self.reading_persistence
            && let Err(error) = worker.try_set(article_id.to_owned(), status, current_time_ms())
        {
            self.reading_persistence_error =
                Some(format!("reading persistence write rejected: {error:?}"));
            return false;
        }
        if self.reading_hydration_pending {
            self.reading_pending_overrides
                .insert(article_id.to_owned(), status);
        }
        self.reading_store
            .set(self.reading_scope.clone(), article, status);
        true
    }

    pub(crate) fn saved_count(&self) -> usize {
        self.reading_store
            .export()
            .into_iter()
            .filter(|record| {
                record.scope == self.reading_scope && record.status == ReadingStatus::Saved
            })
            .count()
    }

    pub(crate) fn retain_selected_item(&mut self) {
        self.selected_item = self
            .selected_item
            .take()
            .filter(|id| self.feed_items.iter().any(|item| item.id == *id));
    }
}
pub(crate) fn setup(state: &mut State, waker: Waker) {
    state.set_waker(waker.clone());
    let Ok(path) = std::env::var(STORAGE_PATH_ENV) else {
        return;
    };
    if path.trim().is_empty() {
        return;
    }
    if !state.persistence_workers_quiesced() {
        return;
    }
    let notify = Arc::new(move || waker()) as reading_persistence_worker::Notify;
    let path: std::path::PathBuf = path.into();
    state.persistence_path = Some(path.clone());
    state.persistence_notify = Some(Arc::clone(&notify));
    let _ = state.start_persistence_workers(path, notify);
}

pub(crate) fn poll(state: &mut State, _: f64, _: &mut Tx) -> bool {
    let remote_changed = state.poll_remote();
    let persistence_changed = state.poll_reading_persistence();
    let history_persistence_changed = state.poll_history_persistence();
    remote_changed || persistence_changed || history_persistence_changed
}

pub(crate) fn refresh_remote_scene(state: &mut State) {
    if let Ok(base_url) = std::env::var(crate::feed::REMOTE_BASE_URL_ENV) {
        state.remote_base_url = TextEdit::new(base_url);
    }
    state.begin_remote_refresh();
}

pub(crate) fn discover_remote_sources_scene(state: &mut State) {
    let _ = discover_remote_sources_with_base_url(state, std::env::var(REMOTE_BASE_URL_ENV).ok());
}

pub(crate) fn discover_remote_sources_with_base_url(
    state: &mut State,
    base_url: Option<String>,
) -> bool {
    let Some(base_url) = base_url else {
        return false;
    };
    state.remote_base_url = TextEdit::new(base_url);
    state.begin_source_discovery();
    true
}

pub(crate) use crate::history_state::history_scene;
#[cfg(test)]
pub(crate) use crate::history_state::history_scene_with_inputs;

fn current_time_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(i64::MAX)
}
