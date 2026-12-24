use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::{Arc, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::TextEdit;
use siftivra_api::ArticleSearchRequest;
use siftivra_core::cache::{CacheFreshness, CachePolicy};
use siftivra_core::feed::FeedItem;
use siftivra_core::refresh::Ticket;

use crate::feed::{
    DEFAULT_HISTORY_QUERY, FeedStatus, HistorySearchResult, history_request,
    load_remote_history_snapshot, source_options_for_items, validate_remote_base_url,
};
use crate::history_persistence_worker;
use crate::state::{RemotePayload, State, Workspace};

#[derive(Clone, Debug)]
/// Ties one local cache lookup to the same refresh that requested the network.
pub(crate) struct HistoryCacheAttempt {
    pub(crate) ticket: Ticket,
    pub(crate) base_url: String,
    pub(crate) request: ArticleSearchRequest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HistoryCacheFreshness {
    Saved,
    Stale,
}

#[derive(Clone, Debug)]
/// Records the provenance of rows still visible after a cached fallback.
pub(crate) struct HistoryCacheDisplay {
    pub(crate) base_url: String,
    pub(crate) request: ArticleSearchRequest,
    pub(crate) freshness: HistoryCacheFreshness,
}

pub(crate) fn classify_history_cache(
    fetched_at_ms: i64,
    now_ms: i64,
) -> Option<HistoryCacheFreshness> {
    match CachePolicy::default()
        .classify(now_ms, fetched_at_ms)
        .ok()?
        .freshness
    {
        CacheFreshness::Fresh => Some(HistoryCacheFreshness::Saved),
        CacheFreshness::Stale => Some(HistoryCacheFreshness::Stale),
        CacheFreshness::Invalid => None,
    }
}

fn current_unix_ms() -> Option<i64> {
    let duration = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
    i64::try_from(duration.as_millis()).ok()
}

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
        let Some(ticket) = self.refresh.start() else {
            self.status = FeedStatus::HistoryError("refresh sequence exhausted".into());
            return;
        };
        let request = history_request(&query);
        self.history_cache_attempt = Some(HistoryCacheAttempt {
            ticket,
            base_url: base_url.clone(),
            request: request.clone(),
        });
        let (sender, receiver) = mpsc::channel();
        self.remote_result = Some(receiver);
        self.status = FeedStatus::HistoryLoading;
        self.request_history_hydration(&base_url, &request, ticket);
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
                self.history_cache_attempt = None;
                self.history_cache_display = None;
                let dropped_rows = result.dropped_rows;
                self.apply_history_rows(base_url, result.items, result.event_ids);
                self.status = if dropped_rows == 0 {
                    FeedStatus::HistoryRefreshed
                } else {
                    FeedStatus::HistoryPartial { dropped_rows }
                };
                if let Some(snapshot) = result.snapshot {
                    self.persist_history_snapshot(snapshot);
                }
            }
            Err(error) => {
                self.status = FeedStatus::HistoryError(error);
            }
        }
    }

    pub(crate) fn apply_history_request_result(
        &mut self,
        ticket: Ticket,
        base_url: String,
        query: String,
        result: Result<HistorySearchResult, String>,
    ) {
        if let Some(attempt) = self.history_cache_attempt.as_ref()
            && attempt.ticket == ticket
            && (self.workspace != Workspace::History
                || self.history_query.text != attempt.request.query
                || base_url != attempt.base_url
                || query != attempt.request.query
                || validate_remote_base_url(&self.remote_base_url.text).as_deref()
                    != Ok(attempt.base_url.as_str()))
        {
            self.history_cache_attempt = None;
        }
        self.apply_history_result(base_url, query, result);
    }

    fn apply_history_rows(
        &mut self,
        base_url: String,
        items: Vec<FeedItem>,
        event_ids: BTreeMap<String, String>,
    ) {
        self.use_endpoint_reading_scope(&base_url);
        self.feed_items = items;
        self.history_event_ids = event_ids;
        self.history_event_session = None;
        self.history_results_base_url = Some(base_url);
        self.history_event_id = None;
        self.history_event_article_id = None;
        self.history_event_items.clear();
        self.history_event_error = None;
        self.history_event_dropped_rows = 0;
        self.history_event_reload_required = false;
        self.history_event_view_start = 0;
        self.source_options = source_options_for_items(&self.feed_items);
        self.selected_source = crate::feed::ALL_SOURCES.to_owned();
        self.refreshed = false;
        self.retain_selected_item();
    }

    pub(crate) fn apply_cached_history_snapshot(
        &mut self,
        ticket: Ticket,
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        result: HistorySearchResult,
        now_ms: i64,
    ) -> bool {
        // Cache callbacks share the active request scope and cannot replace a
        // successful result or rows from a newer workspace/search attempt.
        if !matches!(
            self.status,
            FeedStatus::HistoryLoading | FeedStatus::HistoryError(_)
        ) || !self.history_cache_attempt_matches_current(ticket, &base_url, &request)
        {
            return false;
        }
        let Some(freshness) = classify_history_cache(fetched_at_ms, now_ms) else {
            return false;
        };

        self.apply_history_rows(base_url.clone(), result.items, result.event_ids);
        self.history_cache_display = Some(HistoryCacheDisplay {
            base_url,
            request,
            freshness,
        });
        self.history_cache_attempt = None;
        true
    }

    fn history_cache_attempt_matches_current(
        &self,
        ticket: Ticket,
        base_url: &str,
        request: &ArticleSearchRequest,
    ) -> bool {
        self.workspace == Workspace::History
            && self.history_cache_attempt.as_ref().is_some_and(|attempt| {
                attempt.ticket == ticket
                    && attempt.base_url == base_url
                    && &attempt.request == request
            })
            && self.history_query.text == request.query
            && validate_remote_base_url(&self.remote_base_url.text).as_deref() == Ok(base_url)
    }

    pub(crate) fn discard_history_cache_attempt_if_scope_changed(&mut self) {
        let Some(attempt) = self.history_cache_attempt.as_ref() else {
            return;
        };
        if self.workspace != Workspace::History
            || self.history_query.text != attempt.request.query
            || validate_remote_base_url(&self.remote_base_url.text).as_deref()
                != Ok(attempt.base_url.as_str())
        {
            self.history_cache_attempt = None;
        }
    }

    pub(crate) fn history_cache_notice(&self) -> Option<&'static str> {
        let display = self.history_cache_display.as_ref()?;
        let same_scope = self.workspace == Workspace::History
            && self.history_query.text == display.request.query
            && validate_remote_base_url(&self.remote_base_url.text).as_deref()
                == Ok(display.base_url.as_str());
        match (display.freshness, same_scope) {
            (HistoryCacheFreshness::Saved, true) => Some("Showing saved history"),
            (HistoryCacheFreshness::Stale, true) => Some("Showing stale saved history"),
            (HistoryCacheFreshness::Saved, false) => Some("Showing previous saved history"),
            (HistoryCacheFreshness::Stale, false) => Some("Showing previous stale history"),
        }
    }

    fn request_history_hydration(
        &mut self,
        base_url: &str,
        request: &ArticleSearchRequest,
        ticket: Ticket,
    ) {
        if !self.history_persistence_enabled {
            return;
        }
        let Some(worker) = &self.history_persistence else {
            return;
        };
        if let Err(error) = worker.try_hydrate(ticket, base_url.to_owned(), request.clone()) {
            self.history_persistence_error =
                Some(format!("history persistence hydration rejected: {error:?}"));
        }
    }

    pub(crate) fn persist_history_snapshot(&mut self, snapshot: crate::feed::HistorySnapshotWrite) {
        if self.persistence_state == crate::state::PersistenceState::Starting
            && !self.history_persistence_ready
        {
            self.history_pending_snapshot = Some(snapshot);
            return;
        }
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
        self.discard_history_cache_attempt_if_scope_changed();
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
            changed |= self.apply_history_persistence_event(event);
        }
        changed
    }

    fn apply_history_persistence_event(
        &mut self,
        event: history_persistence_worker::WorkerEvent,
    ) -> bool {
        if event.generation != self.persistence_generation {
            return self.finish_stale_history_worker_event(event.generation, event.event);
        }
        match event.event {
            history_persistence_worker::Event::Hydrated {
                ticket,
                base_url,
                request,
                fetched_at_ms,
                result,
            } => self.apply_history_cache_event(ticket, base_url, request, fetched_at_ms, result),
            history_persistence_worker::Event::Ready => {
                self.mark_history_persistence_ready();
                if let Some(snapshot) = self.history_pending_snapshot.take() {
                    self.persist_history_snapshot(snapshot);
                }
                true
            }
            history_persistence_worker::Event::WriteApplied => true,
            history_persistence_worker::Event::Stopped => {
                self.finish_history_worker_stop();
                true
            }
            history_persistence_worker::Event::Error(error) => {
                self.history_persistence_error = Some(error);
                self.mark_persistence_unavailable();
                true
            }
        }
    }

    fn apply_history_cache_event(
        &mut self,
        ticket: Ticket,
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        result: Result<Box<HistorySearchResult>, String>,
    ) -> bool {
        if !matches!(
            self.status,
            FeedStatus::HistoryLoading | FeedStatus::HistoryError(_)
        ) || !self.history_cache_attempt_matches_current(ticket, &base_url, &request)
        {
            return false;
        }
        match result {
            Ok(result) => {
                let applied = current_unix_ms().is_some_and(|now_ms| {
                    self.apply_cached_history_snapshot(
                        ticket,
                        base_url,
                        request,
                        fetched_at_ms,
                        *result,
                        now_ms,
                    )
                });
                if !applied {
                    self.history_cache_attempt = None;
                }
                applied
            }
            Err(error) => {
                self.history_cache_attempt = None;
                self.history_persistence_error = Some(error);
                true
            }
        }
    }

    fn finish_stale_history_worker_event(
        &mut self,
        generation: u64,
        event: history_persistence_worker::Event,
    ) -> bool {
        if matches!(event, history_persistence_worker::Event::Stopped)
            && self
                .history_persistence
                .as_ref()
                .map(history_persistence_worker::Handle::generation)
                == Some(generation)
            && self
                .history_persistence
                .as_ref()
                .is_some_and(history_persistence_worker::Handle::is_terminated)
        {
            self.history_persistence = None;
            self.history_persistence_stop_pending = false;
            return true;
        }
        false
    }

    fn finish_history_worker_stop(&mut self) {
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
        self.history_persistence_error = Some("history persistence worker stopped".to_owned());
        self.mark_persistence_unavailable();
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
        if let Some(attempt) = self.history_cache_attempt.clone()
            && self.history_cache_attempt_matches_current(
                attempt.ticket,
                &attempt.base_url,
                &attempt.request,
            )
        {
            self.request_history_hydration(&attempt.base_url, &attempt.request, attempt.ticket);
        }
    }
}

pub(crate) fn history_fixture_scene(state: &mut State) {
    const ARTICLE_ID: &str = "history-fixture-article";
    const EVENT_ID: &str = "history-fixture-event";
    const SOURCE_ID: &str = "history-fixture-source";

    state.set_workspace(Workspace::History);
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

    state.status = FeedStatus::HistoryRefreshed;
    state.feed_items = vec![article.clone()];
    state.selected_item = Some(ARTICLE_ID.to_owned());
    state.source_options = source_options_for_items(&state.feed_items);
    state.selected_source = crate::feed::ALL_SOURCES.to_owned();
    state.history_event_ids = BTreeMap::from([(ARTICLE_ID.to_owned(), EVENT_ID.to_owned())]);
    state.history_results_base_url = None;
    state.history_event_session = None;
    state.history_event_id = Some(EVENT_ID.to_owned());
    state.history_event_article_id = None;
    state.history_event_items = vec![event_item];
    state.history_event_error = None;
    state.history_event_dropped_rows = 0;
    state.history_event_reload_required = false;
    state.history_event_view_start = 0;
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
