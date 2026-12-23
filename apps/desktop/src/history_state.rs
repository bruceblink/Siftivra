use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, PoisonError};
use std::thread;

use rune::TextEdit;
use siftivra_core::feed::FeedItem;

use crate::feed::{
    DEFAULT_HISTORY_QUERY, FeedStatus, HistorySearchResult, history_request,
    history_result_from_payload, load_remote_history_snapshot, source_options_for_items,
    validate_remote_base_url,
};
use crate::history_persistence_worker;
use crate::state::{RemotePayload, State, Workspace};

impl State {
    #[cfg(test)]
    pub(crate) fn begin_history_refresh_with<F>(&mut self, query: impl Into<String>, loader: F)
    where
        F: FnOnce(&str, &str) -> Result<Vec<FeedItem>, String> + Send + 'static,
    {
        self.begin_history_refresh_with_payload(query, move |base_url, query| {
            loader(base_url, query).map(HistorySearchResult::session_only)
        });
    }

    pub(crate) fn begin_history_refresh_with_snapshot<F>(
        &mut self,
        query: impl Into<String>,
        loader: F,
    ) where
        F: FnOnce(&str, &str) -> Result<HistorySearchResult, String> + Send + 'static,
    {
        self.begin_history_refresh_with_payload(query, loader);
    }

    fn begin_history_refresh_with_payload<F>(&mut self, query: impl Into<String>, loader: F)
    where
        F: FnOnce(&str, &str) -> Result<HistorySearchResult, String> + Send + 'static,
    {
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.status = FeedStatus::HistoryError(error);
                return;
            }
        };
        let query = query.into();
        if query.trim().is_empty() {
            self.status = FeedStatus::HistoryError("history query must not be empty".into());
            return;
        }
        let query = query.trim().to_owned();
        self.history_query = TextEdit::new(query.clone());
        self.request_history_hydration(&base_url, &query);
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::HistoryError("refresh sequence exhausted".into());
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.remote_result = Some(receiver);
        self.status = FeedStatus::HistoryLoading;
        let waker = Arc::clone(&self.remote_waker);
        thread::spawn(move || {
            let result = loader(&base_url, &query);
            let _ = sender.send((
                ticket,
                RemotePayload::History {
                    base_url,
                    query,
                    result,
                },
            ));
            if let Some(waker) = waker.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                waker();
            }
        });
    }

    pub(crate) fn apply_history_result(
        &mut self,
        base_url: String,
        query: String,
        result: Result<HistorySearchResult, String>,
    ) {
        if self.workspace != Workspace::History {
            return;
        }
        if validate_remote_base_url(&self.remote_base_url.text).as_deref() != Ok(base_url.as_str())
            || self.history_query.text != query
        {
            self.status =
                FeedStatus::HistoryError("history request scope changed; search again".to_owned());
            return;
        }

        match result {
            Ok(result) => {
                self.use_endpoint_reading_scope(&base_url);
                self.feed_items = result.items;
                self.history_event_ids = result.event_ids;
                self.history_event_session = None;
                self.history_results_base_url = Some(base_url);
                self.history_event_id = None;
                self.history_event_items.clear();
                self.history_event_error = None;
                self.source_options = source_options_for_items(&self.feed_items);
                self.selected_source = crate::feed::ALL_SOURCES.to_owned();
                self.refreshed = false;
                self.status = FeedStatus::HistoryRefreshed;
                self.retain_selected_item();
                if let Some(snapshot) = result.snapshot {
                    self.persist_history_snapshot(snapshot);
                }
            }
            Err(error) => {
                self.status = FeedStatus::HistoryError(error);
            }
        }
    }

    fn request_history_hydration(&mut self, base_url: &str, query: &str) {
        if !self.history_persistence_enabled {
            return;
        }
        let Some(worker) = &self.history_persistence else {
            return;
        };
        let request = history_request(query);
        if let Err(error) = worker.try_hydrate(base_url.to_owned(), request) {
            self.history_persistence_error =
                Some(format!("history persistence hydration rejected: {error:?}"));
        }
    }

    pub(crate) fn persist_history_snapshot(&mut self, snapshot: crate::feed::HistorySnapshotWrite) {
        if !self.history_persistence_enabled {
            return;
        }
        let Some(worker) = &self.history_persistence else {
            self.history_pending_snapshot = Some(snapshot);
            return;
        };
        if let Err(error) = worker.try_save(
            snapshot.base_url.clone(),
            snapshot.request.clone(),
            snapshot.fetched_at_ms,
            snapshot.payload.clone(),
        ) {
            self.history_pending_snapshot = Some(snapshot);
            self.history_persistence_error =
                Some(format!("history persistence write rejected: {error:?}"));
        }
    }

    pub(crate) fn poll_history_persistence(&mut self) -> bool {
        let mut changed = false;
        let current_worker_terminated = self
            .history_persistence
            .as_ref()
            .filter(|worker| {
                worker.generation() == self.persistence_generation
                    && self.history_persistence_stop_pending
            })
            .is_some_and(history_persistence_worker::Handle::is_terminated);
        let stale_worker_terminated = self
            .history_persistence
            .as_ref()
            .filter(|worker| worker.generation() != self.persistence_generation)
            .is_some_and(history_persistence_worker::Handle::is_terminated);
        if current_worker_terminated || stale_worker_terminated {
            self.history_persistence = None;
            self.history_persistence_stop_pending = false;
            changed = true;
        } else if let Some(worker) = &self.history_persistence
            && worker.generation() != self.persistence_generation
            && !self.history_persistence_stop_pending
        {
            match worker.try_stop() {
                Ok(()) => self.history_persistence_stop_pending = true,
                Err(history_persistence_worker::SendError::WorkerStopped) => {
                    self.history_persistence = None;
                    changed = true;
                }
                Err(history_persistence_worker::SendError::QueueFull) => {}
            }
        }
        loop {
            let event = self
                .history_persistence
                .as_ref()
                .and_then(|worker| worker.try_event());
            let Some(event) = event else {
                break;
            };
            if event.generation != self.persistence_generation {
                if matches!(event.event, history_persistence_worker::Event::Stopped)
                    && self
                        .history_persistence
                        .as_ref()
                        .map(history_persistence_worker::Handle::generation)
                        == Some(event.generation)
                    && self
                        .history_persistence
                        .as_ref()
                        .is_some_and(history_persistence_worker::Handle::is_terminated)
                {
                    self.history_persistence = None;
                    self.history_persistence_stop_pending = false;
                    changed = true;
                }
                continue;
            }
            match event.event {
                history_persistence_worker::Event::Hydrated {
                    base_url,
                    request,
                    payload,
                } => {
                    if self.workspace == Workspace::History
                        && self.remote_base_url.text == base_url
                        && self.history_query.text == request.query
                        && matches!(self.status, FeedStatus::HistoryLoading)
                    {
                        match history_result_from_payload(&request, &payload) {
                            Ok(result) => {
                                self.use_endpoint_reading_scope(&base_url);
                                self.feed_items = result.items;
                                self.history_event_ids = result.event_ids;
                                self.history_event_session = None;
                                self.history_results_base_url = Some(base_url.clone());
                                self.history_event_id = None;
                                self.history_event_items.clear();
                                self.history_event_error = None;
                                self.source_options = source_options_for_items(&self.feed_items);
                                self.selected_source = crate::feed::ALL_SOURCES.to_owned();
                                self.retain_selected_item();
                                changed = true;
                            }
                            Err(error) => {
                                self.history_persistence_error = Some(error);
                                changed = true;
                            }
                        }
                    }
                }
                history_persistence_worker::Event::Ready => {
                    self.mark_history_persistence_ready();
                    if let Some(snapshot) = self.history_pending_snapshot.take() {
                        self.persist_history_snapshot(snapshot);
                    }
                    changed = true;
                }
                history_persistence_worker::Event::WriteApplied => {
                    changed = true;
                }
                history_persistence_worker::Event::Stopped => {
                    if self
                        .history_persistence
                        .as_ref()
                        .is_some_and(history_persistence_worker::Handle::is_terminated)
                    {
                        self.history_persistence = None;
                        self.history_persistence_stop_pending = false;
                    } else {
                        self.history_persistence_stop_pending = true;
                    }
                    self.history_persistence_enabled = false;
                    self.history_pending_snapshot = None;
                    self.history_persistence_error =
                        Some("history persistence worker stopped".to_owned());
                    self.mark_persistence_unavailable();
                    changed = true;
                }
                history_persistence_worker::Event::Error(error) => {
                    self.history_persistence_error = Some(error);
                    self.mark_persistence_unavailable();
                    changed = true;
                }
            }
        }
        changed
    }

    pub(crate) fn setup_history_persistence(
        &mut self,
        path: PathBuf,
        notify: history_persistence_worker::Notify,
    ) {
        if self.history_persistence.is_some() {
            return;
        }
        self.history_persistence_enabled = true;
        self.history_persistence = Some(history_persistence_worker::spawn(
            path,
            notify,
            self.persistence_generation,
        ));
        if self.workspace == Workspace::History {
            let base_url = self.remote_base_url.text.clone();
            let query = self.history_query.text.clone();
            self.request_history_hydration(&base_url, &query);
        }
    }
}

pub(crate) fn history_fixture_scene(state: &mut State) {
    const ARTICLE_ID: &str = "history-fixture-article";
    const EVENT_ID: &str = "history-fixture-event";
    const SOURCE_ID: &str = "history-fixture-source";

    state.cancel_remote_refresh();
    state.use_local_reading_scope();
    let article = FeedItem::new(
        ARTICLE_ID,
        "History fixture article",
        "https://example.test/history-fixture-article",
        "2026-12-20T03:00:00Z",
        SOURCE_ID,
    );
    let event_item = FeedItem::new(
        "history-fixture-event-item",
        "History fixture event item",
        "https://example.test/history-fixture-event-item",
        "2026-12-20T03:00:00Z",
        SOURCE_ID,
    );

    state.workspace = Workspace::History;
    state.status = FeedStatus::HistoryRefreshed;
    state.feed_items = vec![article.clone()];
    state.selected_item = Some(ARTICLE_ID.to_owned());
    state.source_options = source_options_for_items(&state.feed_items);
    state.selected_source = crate::feed::ALL_SOURCES.to_owned();
    state.history_event_ids = BTreeMap::from([(ARTICLE_ID.to_owned(), EVENT_ID.to_owned())]);
    state.history_results_base_url = None;
    state.history_event_session = None;
    state.history_event_id = Some(EVENT_ID.to_owned());
    state.history_event_items = vec![event_item];
    state.history_event_error = None;
    state.refreshed = false;
}

pub(crate) fn history_scene(state: &mut State) {
    let _ = history_scene_with_inputs(
        state,
        std::env::var(crate::feed::REMOTE_BASE_URL_ENV).ok(),
        std::env::var(crate::feed::HISTORY_QUERY_ENV).ok(),
    );
}

pub(crate) fn history_scene_with_inputs(
    state: &mut State,
    base_url: Option<String>,
    query: Option<String>,
) -> bool {
    // The named scene must enter the archive workspace even when its explicit
    // remote configuration is invalid, so the visible error belongs to the
    // requested workspace rather than the offline Feed view.
    state.set_workspace(Workspace::History);
    let Some(base_url) = base_url else {
        state.cancel_remote_refresh();
        state.status =
            FeedStatus::HistoryError("history scene requires SIFTIVRA_REMOTE_BASE_URL".into());
        return false;
    };
    let query = query.unwrap_or_else(|| DEFAULT_HISTORY_QUERY.to_owned());
    if query.trim().is_empty() {
        state.cancel_remote_refresh();
        state.status = FeedStatus::HistoryError("history query must not be empty".into());
        return false;
    }
    state.remote_base_url = TextEdit::new(base_url);
    state.begin_history_refresh_with_snapshot(query, load_remote_history_snapshot);
    state.remote_result.is_some()
}
