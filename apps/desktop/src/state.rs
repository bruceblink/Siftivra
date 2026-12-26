use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

pub(crate) use crate::persistence_session::PersistenceState;
use rune::{TextEdit, Tx, Waker};
use siftivra_api::{DiscoveredNode, HttpTransport, RemoteNodeIdentity, RequestId, UreqTransport};
use siftivra_contract::ArticleEventPage;
use siftivra_core::archive::Request as ArchiveRequest;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::{ReadingScope, ReadingStatus, ReadingStore};
use siftivra_core::refresh::{RefreshGate, Ticket};
use siftivra_core::virtual_feed::ScrollAnchor;

use crate::crawler_all_sources::load_all_crawler_fixture_items;
use crate::crawler_catalog::{CrawlerSourceSummary, reviewed_sources};
use crate::crawler_fixture::load_mixed_language_fixture_items;
use crate::crawler_worker::{CrawlerRequestControl, CrawlerSupervisor, CrawlerWorker};
use crate::design_system::Appearance;
use crate::feed::{
    ALL_SOURCES, DEFAULT_HISTORY_QUERY, FeedStatus, HistorySearchResult, SourceCatalog,
    SourceOption, apply_fixture_result, fixture_sources, load_fixture_items,
    source_options_for_items,
};
use crate::history_persistence_worker;
use crate::reading_persistence::ReadingOutboxPending;
use crate::reading_persistence_worker::{self, STORAGE_PATH_ENV};
#[cfg(test)]
use crate::remote_feed_result::RemoteFeedResult;

mod crawler_state;
mod discover_mock;
#[cfg(test)]
#[path = "state/discover_mock_tests.rs"]
mod discover_mock_tests;
mod feed_column;
#[cfg(test)]
mod feed_column_tests;
mod feed_new_items;
mod feed_scroll;
mod feed_time;
#[cfg(test)]
mod feed_time_tests;
mod feed_type;
#[cfg(test)]
mod feed_type_tests;
pub(crate) mod node_remote;
mod quit_guard;
mod reading_scope;
mod remote_feed;
mod remote_worker;
mod source_selection;
mod visible_items;
mod workspace_view;

#[cfg(test)]
mod quit_guard_tests;

#[cfg(test)]
mod remote_worker_tests;

#[cfg(test)]
mod reading_scope_tests;

pub(crate) use crate::crawler_worker::on_quit_cleanup;
pub(crate) use feed_column::FeedColumnFilter;
pub(crate) use feed_column::FeedColumnIndex;
pub(crate) use feed_time::FeedTimeRange;
use feed_time::current_time_ms;
pub(crate) use feed_type::{FeedTypeFilter, FeedTypeIndex};
pub(crate) use quit_guard::on_window_close;
pub(crate) use quit_guard::{PendingQuitAction, PendingQuitState, on_quit_request_with_reason};
pub(crate) use reading_scope::node_reading_scope;
#[cfg(test)]
pub(crate) use remote_feed::discover_remote_sources_with_base_url;
pub(crate) use remote_feed::{discover_remote_sources_scene, refresh_remote_scene};
#[cfg(test)]
pub(crate) use remote_worker::MAX_ACTIVE_REMOTE_REQUESTS;
pub(crate) use remote_worker::{RemoteRequestKind, RemoteWorkerOperation};
#[cfg(test)]
pub(crate) use visible_items::filtered_items;
pub(crate) use visible_items::filtered_items_for_state;

pub(crate) enum RemotePayload {
    NodeFeed {
        base_url: String,
        selected_source: String,
        time_range: FeedTimeRange,
        result: Result<node_remote::NodeFeed, node_remote::NodeFeedError>,
    },
    NodeSources {
        base_url: String,
        result: Result<(RemoteNodeIdentity, SourceCatalog), String>,
    },
    NodeHistory {
        base_url: String,
        request: siftivra_api::ArticleSearchRequest,
        result: Result<(DiscoveredNode, Result<HistorySearchResult, String>), String>,
    },
    #[cfg(test)]
    Feed {
        base_url: String,
        selected_source: String,
        time_range: FeedTimeRange,
        result: Result<RemoteFeedResult, String>,
    },
    #[cfg(test)]
    Sources {
        base_url: String,
        result: Result<Vec<SourceOption>, String>,
    },
    #[cfg(test)]
    History {
        base_url: String,
        request: siftivra_api::ArticleSearchRequest,
        result: Result<HistorySearchResult, String>,
    },
    HistoryEvent {
        base_url: String,
        request: ArchiveRequest,
        result: Result<ArticleEventPage, crate::history_event::HistoryEventLoadError>,
    },
}

type RemoteMessage = (Ticket, RemotePayload);
type RemoteReceiver = Receiver<RemoteMessage>;
type SharedWaker = Arc<Mutex<Option<Waker>>>;

pub(crate) const REMOTE_HISTORY_REQUEST_ID: RequestId = RequestId::new(3);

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
pub(crate) const MAX_PENDING_READING_UPDATES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Workspace {
    Feed,
    Discover,
    History,
    ReadingList,
    Hidden,
}

pub(crate) struct WorkspaceFeedView {
    pub(crate) items: Vec<FeedItem>,
    pub(crate) source_options: Vec<SourceOption>,
    pub(crate) displayed_source_catalog: Option<SourceCatalog>,
    pub(crate) selected_source: String,
    pub(crate) status: FeedStatus,
    pub(crate) refreshed: bool,
    pub(crate) displayed_feed_time_range: Option<FeedTimeRange>,
    selection: workspace_view::WorkspaceSelection,
    pub(crate) reading_scope: ReadingScope,
    pub(crate) retained_feed_source_fallback: bool,
}

/// Keeps the latest accepted reading mutation until its database write is acknowledged.
#[derive(Clone, Copy)]
pub(crate) struct PendingReadingUpdate {
    pub(crate) mutation_id: u64,
    pub(crate) status: ReadingStatus,
    pub(crate) updated_at_ms: i64,
    pub(crate) queued_generation: Option<u64>,
    /// The Outbox COMMIT completed, so this update survives application exit.
    pub(crate) durably_queued: bool,
    pub(crate) admission_unknown: bool,
    pub(crate) previous_status: ReadingStatus,
}

pub(crate) struct State {
    pub(crate) feed_time_range: FeedTimeRange,
    pub(crate) feed_column_filter: FeedColumnFilter,
    pub(crate) feed_column_menu_open: bool,
    pub(crate) feed_type_filter: FeedTypeFilter,
    pub(crate) feed_type_menu_open: bool,
    pub(crate) displayed_feed_time_range: Option<FeedTimeRange>,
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
    pub(crate) crawler_refresh: RefreshGate,
    pub(crate) crawler_worker: Option<CrawlerWorker>,
    pub(crate) crawler_supervisor: CrawlerSupervisor,
    pub(crate) crawler_controls: Vec<CrawlerRequestControl>,
    pub(crate) crawler_previous_status: Option<FeedStatus>,
    pub(crate) crawler_select_first: bool,
    pub(crate) crawler_fixture: Option<crawler_state::CrawlerFixture>,
    #[cfg(test)]
    pub(crate) crawler_cleanup_observer:
        Option<std::sync::mpsc::SyncSender<crate::crawler_worker::CleanupReport>>,
    pub(crate) refreshed: bool,
    pub(crate) feed_items: Vec<FeedItem>,
    pub(crate) status: FeedStatus,
    pub(crate) selected_source: String,
    pub(crate) selected_item: Option<String>,
    pub(crate) filter_text: TextEdit,
    pub(crate) history_query: TextEdit,
    pub(crate) history_filters: crate::history_state::HistoryFilters,
    pub(crate) remote_base_url: TextEdit,
    pub(crate) history_results_base_url: Option<String>,
    pub(crate) history_results_request: Option<siftivra_api::ArticleSearchRequest>,
    pub(crate) history_search_mode: Option<siftivra_contract::ArticleSearchMode>,
    pub(crate) history_results_previous: bool,
    pub(crate) remote_result: Option<RemoteReceiver>,
    pub(crate) remote_waker: SharedWaker,
    pub(crate) remote_ticket: Option<Ticket>,
    pub(crate) remote_control: Option<RemoteTransportControl>,
    pub(crate) remote_request_kind: Option<RemoteRequestKind>,
    pub(crate) pending_remote_request: Option<remote_worker::PendingRemoteRequest>,
    pub(crate) active_remote_workers: Arc<AtomicUsize>,
    pub(crate) source_options: Vec<crate::feed::SourceOption>,
    /// The most recently discovered directory and the normalized endpoint that supplied it.
    pub(crate) remote_source_directory: Option<(String, Vec<SourceOption>)>,
    pub(crate) remote_source_directory_node: Option<RemoteNodeIdentity>,
    /// Metadata for the most recently discovered directory and its node.
    pub(crate) remote_source_catalog: Option<(RemoteNodeIdentity, SourceCatalog)>,
    /// Metadata associated with the displayed Feed, retained on failed refreshes.
    pub(crate) displayed_source_catalog: Option<SourceCatalog>,
    /// The endpoint of the last successfully connected remote Feed.
    pub(crate) remote_feed_endpoint: Option<String>,
    pub(crate) remote_feed_node: Option<RemoteNodeIdentity>,
    /// Display retained rows from all sources while keeping the requested source for retry.
    pub(crate) retained_feed_source_fallback: bool,
    pub(crate) history_results_node: Option<RemoteNodeIdentity>,
    pub(crate) discover_return_view: Option<WorkspaceFeedView>,
    pub(crate) discover_mock_return: Option<discover_mock::DiscoverMockReturn>,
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
    /// One-time viewport correction after replacing the visible feed rows.
    pub(crate) feed_scroll_restore: Option<f64>,
    pub(crate) feed_scroll_viewport_height: f64,
    pub(crate) feed_scroll_scope: String,
    /// Session-only notice for newly loaded articles in the displayed Feed.
    pub(crate) feed_new_items: feed_new_items::FeedNewItems,
    pub(crate) workspace: Workspace,
    pub(crate) history_return_view: Option<WorkspaceFeedView>,
    pub(crate) remote_previous_status: Option<FeedStatus>,
    /// Session-only reading state. SQLite persistence is a later integration boundary.
    pub(crate) reading_scope: ReadingScope,
    pub(crate) reading_scope_hydration: Option<reading_scope::ScopeHydrationRequest>,
    pub(crate) next_reading_scope_hydration_id: u64,
    pub(crate) reading_store: ReadingStore,
    pub(crate) reading_persistence: Option<reading_persistence_worker::Handle>,
    pub(crate) reading_persistence_error: Option<String>,
    pub(crate) reading_persistence_activity: Option<String>,
    pub(crate) reading_outbox_pending: BTreeMap<(ReadingScope, String), ReadingOutboxPending>,
    pub(crate) reading_unknown_operation_ids: BTreeSet<String>,
    pub(crate) reading_outbox_pair_verified: bool,
    pub(crate) reading_hydration_pending: bool,
    pub(crate) reading_pending_updates: BTreeMap<(ReadingScope, String), PendingReadingUpdate>,
    pub(crate) next_reading_mutation_id: u64,
    pub(crate) history_persistence: Option<history_persistence_worker::Handle>,
    pub(crate) history_persistence_error: Option<String>,
    pub(crate) history_persistence_enabled: bool,
    pub(crate) history_pending_snapshot: Option<crate::feed::HistorySnapshotWrite>,
    pub(crate) persistence_generation: u64,
    pub(crate) pending_quit: PendingQuitState,
    pub(crate) pending_quit_deadline: Option<std::time::Instant>,
    pub(crate) reading_persistence_stop_pending: bool,
    pub(crate) history_persistence_stop_pending: bool,
    pub(crate) persistence_state: PersistenceState,
    pub(crate) persistence_path: Option<std::path::PathBuf>,
    pub(crate) persistence_notify: Option<reading_persistence_worker::Notify>,
    pub(crate) reading_persistence_ready: bool,
    pub(crate) history_persistence_ready: bool,
    pub(crate) history_event_ids: BTreeMap<String, String>,
    pub(crate) history_cache_attempt: Option<crate::history_state::HistoryCacheAttempt>,
    pub(crate) history_cache_display: Option<crate::history_state::HistoryCacheDisplay>,
    pub(crate) history_event_session: Option<siftivra_core::archive::Session>,
    pub(crate) history_event_id: Option<String>,
    pub(crate) history_event_article_id: Option<String>,
    pub(crate) history_event_items: Vec<FeedItem>,
    pub(crate) history_event_error: Option<String>,
    pub(crate) history_event_dropped_rows: usize,
    pub(crate) history_event_reload_required: bool,
    pub(crate) history_event_view_start: usize,
}

mod defaults;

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
        if self.discover_mock_return.is_some() {
            return;
        }
        self.cancel_remote_refresh();
        self.set_workspace(Workspace::Discover);
        self.use_local_reading_scope();
        self.apply_discover_fixture_result(load_all_crawler_fixture_items());
    }

    pub(crate) fn apply_discover_fixture_result(&mut self, result: Result<Vec<FeedItem>, String>) {
        self.displayed_source_catalog = None;
        match result {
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
        state.clear_history_results();
        state.use_local_reading_scope();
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
        state.clear_history_results();
        match load_fixture_items() {
            Ok(items) => {
                state.use_local_reading_scope();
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
        self.clear_feed_new_items();
        if self.crawler_fixture.is_some() {
            self.cancel_crawler_refresh();
        }
        self.crawler_fixture = None;
        self.remote_feed_endpoint = None;
        self.remote_feed_node = None;
        self.retained_feed_source_fallback = false;
        self.remote_source_directory = None;
        self.remote_source_directory_node = None;
        self.remote_source_catalog = None;
        self.displayed_source_catalog = None;
        self.discover_return_view = None;
        self.cancel_remote_refresh();
        if let Some(ticket) = self.refresh.start() {
            let result = load_fixture_items();
            if self.refresh.settle(ticket) {
                let (mut items, status) = apply_fixture_result(&self.feed_items, result);
                if matches!(status, FeedStatus::Refreshed) {
                    self.select_feed_column(FeedColumnFilter::All);
                    self.select_feed_type(FeedTypeFilter::All);
                    self.use_local_reading_scope();
                    items = self.filter_fixture_time(items, current_time_ms() as u64);
                    self.displayed_feed_time_range = Some(self.feed_time_range);
                }
                self.feed_items = items;
                self.refreshed = matches!(status, FeedStatus::Refreshed);
                self.status = status;
                if self.refreshed {
                    self.clear_history_results();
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

    /// Describes retained History results without exposing the query or endpoint.
    pub(crate) fn history_result_notice(&self) -> Option<&'static str> {
        use crate::history_state::HistoryCacheFreshness;

        if self.workspace != Workspace::History {
            return None;
        }
        if let Some(display) = &self.history_cache_display {
            let same_scope = self.history_scope_matches(&display.base_url, &display.request);
            return Some(match (display.freshness, same_scope) {
                (HistoryCacheFreshness::Saved, true) => "Showing saved history",
                (HistoryCacheFreshness::Stale, true) => "Showing stale saved history",
                (HistoryCacheFreshness::Saved, false) => "Showing previous saved history",
                (HistoryCacheFreshness::Stale, false) => "Showing previous stale history",
            });
        }
        let request = self.history_results_request.as_ref()?;
        let same_scope =
            self.history_scope_matches(self.history_results_base_url.as_deref()?, request);
        (!same_scope || self.history_results_previous).then_some("Showing previous history results")
    }

    pub(crate) fn clear_history_results(&mut self) {
        self.history_results_base_url = None;
        self.history_results_node = None;
        self.history_results_request = None;
        self.history_search_mode = None;
        self.history_results_previous = false;
        self.history_cache_display = None;
        self.history_event_ids.clear();
        self.history_event_session = None;
        self.history_event_id = None;
        self.history_event_article_id = None;
        self.history_event_items.clear();
        self.history_event_error = None;
        self.history_event_dropped_rows = 0;
        self.history_event_reload_required = false;
        self.history_event_view_start = 0;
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

pub(crate) fn poll(state: &mut State, _: f64, tx: &mut Tx) -> bool {
    const CRAWLER_WAKE: rune::WakeKey = rune::WakeKey::new(0x5349_4654_4352_4157);
    let remote_changed = state.poll_remote();
    let crawler_changed = state.poll_crawler_worker();
    // An idle native window may coalesce an app wake before the result is polled.
    // Keep one timer armed only while this request is loading.
    if state.status == FeedStatus::CrawlerLoading {
        tx.wake_after_key(CRAWLER_WAKE, std::time::Duration::from_millis(100));
    } else {
        tx.cancel_wake(CRAWLER_WAKE);
    }
    let persistence_changed = state.poll_reading_persistence();
    let history_persistence_changed = state.poll_history_persistence();
    let quit_reissued = state.poll_pending_quit();
    state.schedule_quit_deadline(tx);
    if let Some(action) = quit_reissued {
        match action {
            PendingQuitAction::Cancel => tx.cancel_quit(),
            PendingQuitAction::Reissue(reason) => tx.request_quit_with_reason(reason),
        }
    }
    remote_changed
        || crawler_changed
        || persistence_changed
        || history_persistence_changed
        || quit_reissued.is_some()
}

pub(crate) use crate::history_state::history_scene;
#[cfg(test)]
pub(crate) use crate::history_state::history_scene_with_inputs;
