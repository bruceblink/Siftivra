use std::collections::BTreeMap;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{TextEdit, Tx, Waker};
use siftivra_api::{HttpTransport, RequestId, UreqTransport};
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::{ArticleKey, ReadingScope, ReadingStatus, ReadingStore};
use siftivra_core::refresh::{RefreshGate, Ticket};
use siftivra_core::virtual_feed::{ScrollAnchor, VirtualFeedWindow};
use siftivra_storage::StorageScope;

use crate::feed::{
    ALL_SOURCES, DEFAULT_HISTORY_QUERY, DEFAULT_REMOTE_SOURCE_ID, FeedStatus, HistorySearchResult,
    REMOTE_BASE_URL_ENV, REMOTE_FEED_REQUEST_ID, REMOTE_SOURCES_REQUEST_ID, SourceOption,
    apply_fixture_result, fixture_sources, load_fixture_items,
    load_remote_items_for_source_with_transport, load_remote_sources_with_transport,
    source_options_for_items, validate_remote_base_url,
};
use crate::history_persistence_worker;
use crate::key_provider::{PlatformKeyProvider, StorageKeyProvider};
use crate::remote_feed_result::RemoteFeedResult;
use crate::reading_persistence_worker::{self, STORAGE_PATH_ENV};

pub(crate) enum RemotePayload {
    Feed(Result<RemoteFeedResult, String>),
    Sources(Result<Vec<SourceOption>, String>),
    History(Result<HistorySearchResult, String>),
}

type RemoteMessage = (Ticket, RemotePayload);
type RemoteReceiver = Receiver<RemoteMessage>;
type SharedWaker = Arc<Mutex<Option<Waker>>>;

pub(crate) struct RemoteTransportControl {
    transport: UreqTransport,
    request_id: RequestId,
}

impl RemoteTransportControl {
    fn new(transport: UreqTransport, request_id: RequestId) -> Self {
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

pub(crate) const FEED_ROW_HEIGHT: f64 = 88.0;
pub(crate) const FEED_OVERSCAN_ROWS: usize = 2;
const MAX_PENDING_READING_OVERRIDES: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Workspace {
    Feed,
    History,
    ReadingList,
    Hidden,
}

pub(crate) struct State {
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
    remote_control: Option<RemoteTransportControl>,
    pub(crate) source_options: Vec<crate::feed::SourceOption>,
    pub(crate) feed_scroll_anchor: Option<ScrollAnchor>,
    pub(crate) feed_scroll_offset: f64,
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
}

impl Default for State {
    fn default() -> Self {
        let reading_scope = ReadingScope::new("desktop", "local", "default")
            .expect("desktop reading scope is valid");
        Self {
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
            feed_scroll_anchor: None,
            feed_scroll_offset: 0.0,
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
        }
    }
}

impl State {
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
    /// A changed filter/source scope starts from the top so an old anchor
    /// cannot place a new result set at an unrelated row.
    pub(crate) fn record_feed_scroll(
        &mut self,
        total_rows: usize,
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
    ) {
        let scope_changed = !self.feed_scroll_scope.is_empty() && self.feed_scroll_scope != scope;
        if self.feed_scroll_scope != scope {
            self.feed_scroll_scope = scope.to_owned();
            self.feed_scroll_anchor = None;
            self.feed_scroll_offset = 0.0;
        }
        let viewport_height = if viewport_height.is_finite() && viewport_height > 0.0 {
            viewport_height
        } else {
            FEED_ROW_HEIGHT
        };
        let Some(window) = VirtualFeedWindow::new(
            total_rows,
            FEED_ROW_HEIGHT,
            viewport_height,
            if scope_changed { 0.0 } else { scroll_offset },
            FEED_OVERSCAN_ROWS,
        ) else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_offset = 0.0;
            return;
        };
        self.feed_scroll_offset = window.normalized_scroll_offset();
        self.feed_scroll_anchor = window.anchor();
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
                self.selected_source = ALL_SOURCES.to_owned();
                self.refreshed = false;
                self.status = FeedStatus::RemoteRefreshed;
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
        if self.workspace != workspace {
            self.cancel_remote_refresh();
            self.workspace = workspace;
            self.selected_item = None;
            self.feed_scroll_anchor = None;
            self.feed_scroll_offset = 0.0;
            self.feed_scroll_scope.clear();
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
            .filter(|record| record.status == ReadingStatus::Saved)
            .count()
    }

    pub(crate) fn poll_reading_persistence(&mut self) -> bool {
        let mut changed = false;
        let stale_worker_terminated = self
            .reading_persistence
            .as_ref()
            .filter(|worker| worker.generation() != self.persistence_generation)
            .is_some_and(reading_persistence_worker::Handle::is_terminated);
        if stale_worker_terminated {
            self.reading_persistence = None;
            self.reading_persistence_stop_pending = false;
            changed = true;
        } else if let Some(worker) = &self.reading_persistence
            && worker.generation() != self.persistence_generation
            && !self.reading_persistence_stop_pending
        {
            match worker.try_stop() {
                Ok(()) => self.reading_persistence_stop_pending = true,
                Err(reading_persistence_worker::SendError::WorkerStopped) => {
                    self.reading_persistence = None;
                    changed = true;
                }
                Err(reading_persistence_worker::SendError::QueueFull) => {}
            }
        }
        loop {
            let event = self
                .reading_persistence
                .as_ref()
                .and_then(|worker| worker.try_event());
            let Some(event) = event else {
                break;
            };
            if event.generation != self.persistence_generation {
                if matches!(event.event, reading_persistence_worker::Event::Stopped)
                    && self
                        .reading_persistence
                        .as_ref()
                        .map(reading_persistence_worker::Handle::generation)
                        == Some(event.generation)
                {
                    self.reading_persistence = None;
                    self.reading_persistence_stop_pending = false;
                    changed = true;
                }
                continue;
            }
            match event.event {
                reading_persistence_worker::Event::Hydrated(records) => {
                    for (article_key, status) in records {
                        if self.reading_pending_overrides.contains_key(&article_key) {
                            continue;
                        }
                        if let Some(article) = ArticleKey::new(article_key) {
                            self.reading_store
                                .set(self.reading_scope.clone(), article, status);
                        }
                    }
                    changed = true;
                }
                reading_persistence_worker::Event::Ready => {
                    self.reading_persistence_error = None;
                    self.reading_hydration_pending = false;
                    self.reading_pending_overrides.clear();
                    changed = true;
                }
                reading_persistence_worker::Event::WriteApplied => {
                    changed = true;
                }
                reading_persistence_worker::Event::Stopped => {
                    self.reading_persistence = None;
                    self.reading_persistence_stop_pending = false;
                    self.reading_persistence_error =
                        Some("reading persistence worker stopped".to_owned());
                    self.reading_hydration_pending = false;
                    self.reading_pending_overrides.clear();
                    changed = true;
                }
                reading_persistence_worker::Event::Error(error) => {
                    self.reading_persistence_error = Some(error);
                    self.reading_hydration_pending = false;
                    self.reading_pending_overrides.clear();
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn persistence_workers_quiesced(&self) -> bool {
        self.reading_persistence.is_none() && self.history_persistence.is_none()
    }

    pub(crate) fn rollover_persistence_session(&mut self) -> u64 {
        self.persistence_generation = self
            .persistence_generation
            .checked_add(1)
            .expect("persistence generation exhausted");
        self.reading_hydration_pending = false;
        self.reading_pending_overrides.clear();
        self.history_persistence_enabled = false;
        self.history_pending_snapshot = None;
        self.reading_persistence_stop_pending = false;
        self.history_persistence_stop_pending = false;
        if let Some(worker) = &self.reading_persistence {
            match worker.try_stop() {
                Ok(()) => self.reading_persistence_stop_pending = true,
                Err(reading_persistence_worker::SendError::WorkerStopped) => {
                    self.reading_persistence = None;
                }
                Err(reading_persistence_worker::SendError::QueueFull) => {}
            }
        }
        if let Some(worker) = &self.history_persistence {
            match worker.try_stop() {
                Ok(()) => self.history_persistence_stop_pending = true,
                Err(history_persistence_worker::SendError::WorkerStopped) => {
                    self.history_persistence = None;
                }
                Err(history_persistence_worker::SendError::QueueFull) => {}
            }
        }
        self.persistence_generation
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
        state.rollover_persistence_session();
        return;
    }
    let scope = StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("desktop reading storage scope is valid");
    let provider: Arc<dyn StorageKeyProvider> = Arc::new(PlatformKeyProvider::default());
    let notify = Arc::new(move || waker()) as reading_persistence_worker::Notify;
    state.reading_persistence = Some(reading_persistence_worker::spawn(
        path.clone().into(),
        scope,
        Arc::clone(&provider),
        Arc::clone(&notify),
        state.persistence_generation,
    ));
    state.reading_hydration_pending = true;
    state.setup_history_persistence(path.into(), provider, notify);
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
