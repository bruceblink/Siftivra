use std::collections::BTreeMap;
use std::time::Instant;

use siftivra_api::{DEFAULT_REQUEST_TIMEOUT, UreqTransport};
#[cfg(test)]
use siftivra_contract::ArticleEventResponse;
use siftivra_contract::{ArticleEventPage, ArticleEventRequest};
use siftivra_core::archive::{Identity, Page, PageError, Request as ArchiveRequest};

use crate::feed::{FeedStatus, REMOTE_HISTORY_EVENT_REQUEST_ID, validate_remote_base_url};
use crate::history_event::{HistoryEventLoadError, history_items};
use crate::state::{
    RemotePayload, RemoteRequestKind, RemoteTransportControl, RemoteWorkerOperation, State,
    Workspace, node_remote,
};

const HISTORY_EVENT_VISIBLE_ROWS: usize = 4;
const MAX_EMPTY_EVENT_PAGES: usize = 5;

impl State {
    fn history_event_endpoint(&self) -> Result<String, String> {
        if self.workspace != Workspace::History {
            return Err("history event endpoint changed; search again".to_owned());
        }
        let Some(history_endpoint) = &self.history_results_base_url else {
            return Err("search the selected history service before loading event details".into());
        };
        let current_endpoint = validate_remote_base_url(&self.remote_base_url.text)?;
        if &current_endpoint != history_endpoint {
            return Err("history event endpoint changed; search again".to_owned());
        }
        Ok(history_endpoint.clone())
    }

    /// Starts the first read-only event page for a selected History result.
    pub(crate) fn begin_history_event_refresh(&mut self, article_id: &str) {
        self.begin_history_event_refresh_for_article(article_id, false);
    }

    fn begin_history_event_refresh_for_article(&mut self, article_id: &str, preserve_rows: bool) {
        let Some((base_url, request)) =
            self.prepare_history_event_request(article_id, preserve_rows)
        else {
            return;
        };
        let mut transport = UreqTransport::new()
            .without_redirects()
            .with_service_retry_delays(&base_url, self.service_retry_delays.clone());
        let node = self.history_results_node.clone();
        let control =
            RemoteTransportControl::new(transport.clone(), REMOTE_HISTORY_EVENT_REQUEST_ID);
        self.spawn_history_event_request(
            base_url,
            request,
            move |base_url, http_request| {
                node_remote::load_history_event(
                    &base_url,
                    node.as_ref(),
                    &http_request,
                    &mut transport,
                )
            },
            Some(control),
        );
    }

    /// Starts the next cursor page after the current event page.
    pub(crate) fn load_next_history_event(&mut self) {
        if self.workspace != Workspace::History
            || self.history_event_reload_required
            || self.history_event_busy()
        {
            return;
        }
        self.history_event_empty_pages = 0;
        self.history_event_deadline = Instant::now().checked_add(DEFAULT_REQUEST_TIMEOUT);
        self.start_next_history_event();
    }

    fn start_next_history_event(&mut self) {
        if self.workspace != Workspace::History
            || self.history_event_reload_required
            || matches!(self.status, FeedStatus::HistoryEventLoading)
        {
            return;
        }
        let base_url = match self.history_event_endpoint() {
            Ok(base_url) => base_url,
            Err(error) => {
                self.set_history_event_error(error);
                return;
            }
        };
        let Some(request) = self
            .history_event_session
            .as_mut()
            .and_then(siftivra_core::archive::Session::start)
        else {
            return;
        };
        let remaining = self
            .history_event_deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_default();
        if remaining.is_zero() {
            self.fail_history_event_request(&request, "history event deadline elapsed".into());
            return;
        }
        let mut transport = UreqTransport::with_timeout(remaining)
            .without_redirects()
            .with_service_retry_delays(&base_url, self.service_retry_delays.clone());
        let node = self.history_results_node.clone();
        let control =
            RemoteTransportControl::new(transport.clone(), REMOTE_HISTORY_EVENT_REQUEST_ID);
        self.spawn_history_event_request(
            base_url,
            request,
            move |base_url, http_request| {
                node_remote::load_history_event(
                    &base_url,
                    node.as_ref(),
                    &http_request,
                    &mut transport,
                )
            },
            Some(control),
        );
    }

    #[cfg(test)]
    pub(crate) fn begin_history_event_refresh_with<F>(&mut self, article_id: &str, loader: F)
    where
        F: FnOnce(&ArticleEventRequest) -> Result<ArticleEventResponse, String> + Send + 'static,
    {
        self.begin_history_event_refresh_with_load_error(article_id, move |request| {
            let response = loader(request).map_err(HistoryEventLoadError::Request)?;
            ArticleEventPage::from_strict_response(response, request).map_err(|error| {
                if error == siftivra_contract::HistoryValidationError::IdentityChanged {
                    HistoryEventLoadError::IdentityChanged
                } else {
                    HistoryEventLoadError::Request(
                        "history event response failed validation".into(),
                    )
                }
            })
        });
    }

    #[cfg(test)]
    pub(crate) fn begin_history_event_refresh_with_load_error<F>(
        &mut self,
        article_id: &str,
        loader: F,
    ) where
        F: FnOnce(&ArticleEventRequest) -> Result<ArticleEventPage, HistoryEventLoadError>
            + Send
            + 'static,
    {
        let Some((base_url, request)) = self.prepare_history_event_request(article_id, false)
        else {
            return;
        };
        self.spawn_history_event_request(
            base_url,
            request,
            move |_, http_request| loader(&http_request),
            None,
        );
    }

    fn prepare_history_event_request(
        &mut self,
        article_id: &str,
        preserve_rows: bool,
    ) -> Option<(String, ArchiveRequest)> {
        let base_url = match self.history_event_endpoint() {
            Ok(base_url) => base_url,
            Err(error) => {
                self.set_history_event_error(error);
                return None;
            }
        };
        self.cancel_remote_refresh();
        let Some(event_id) = self.history_event_ids.get(article_id).cloned() else {
            self.set_history_event_error("selected history article has no registered event".into());
            return None;
        };
        let Some(session) = siftivra_core::archive::Session::new(event_id.clone()) else {
            self.set_history_event_error("history event id is invalid".into());
            return None;
        };
        self.history_event_session = Some(session);
        self.history_event_empty_pages = 0;
        self.history_event_deadline = Instant::now().checked_add(DEFAULT_REQUEST_TIMEOUT);
        self.history_event_id = Some(event_id);
        self.history_event_article_id = Some(article_id.to_owned());
        self.history_event_error = None;
        if !preserve_rows {
            self.history_event_items.clear();
            self.history_event_dropped_rows = 0;
            self.history_event_reload_required = false;
            self.history_event_view_start = 0;
        }
        let Some(request) = self
            .history_event_session
            .as_mut()
            .and_then(siftivra_core::archive::Session::start)
        else {
            self.set_history_event_error("history event request sequence exhausted".into());
            return None;
        };
        Some((base_url, request))
    }

    #[cfg(test)]
    pub(crate) fn load_next_history_event_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&ArticleEventRequest) -> Result<ArticleEventResponse, String> + Send + 'static,
    {
        self.load_next_history_event_with_load_error(move |request| {
            let response = loader(request).map_err(HistoryEventLoadError::Request)?;
            ArticleEventPage::from_strict_response(response, request).map_err(|error| {
                if error == siftivra_contract::HistoryValidationError::IdentityChanged {
                    HistoryEventLoadError::IdentityChanged
                } else {
                    HistoryEventLoadError::Request(
                        "history event response failed validation".into(),
                    )
                }
            })
        });
    }

    #[cfg(test)]
    pub(crate) fn load_next_history_event_with_load_error<F>(&mut self, loader: F)
    where
        F: FnOnce(&ArticleEventRequest) -> Result<ArticleEventPage, HistoryEventLoadError>
            + Send
            + 'static,
    {
        if self.history_event_reload_required
            || matches!(self.status, FeedStatus::HistoryEventLoading)
        {
            return;
        }
        let base_url = match self.history_event_endpoint() {
            Ok(base_url) => base_url,
            Err(error) => {
                self.set_history_event_error(error);
                return;
            }
        };
        let Some(request) = self
            .history_event_session
            .as_mut()
            .and_then(siftivra_core::archive::Session::start)
        else {
            return;
        };
        self.spawn_history_event_request(
            base_url,
            request,
            move |_, http_request| loader(&http_request),
            None,
        );
    }

    pub(crate) fn history_event_id_for_article(&self, article_id: &str) -> Option<&str> {
        self.history_event_ids.get(article_id).map(String::as_str)
    }

    pub(crate) fn history_event_items(&self) -> &[siftivra_core::feed::FeedItem] {
        &self.history_event_items
    }

    /// Shows at most one panel-sized slice of already accepted event rows.
    pub(crate) fn history_event_visible_items(&self) -> &[siftivra_core::feed::FeedItem] {
        let end = self
            .history_event_view_start
            .saturating_add(HISTORY_EVENT_VISIBLE_ROWS)
            .min(self.history_event_items.len());
        let start = self.history_event_view_start.min(end);
        &self.history_event_items[start..end]
    }

    pub(crate) fn history_event_has_previous(&self) -> bool {
        self.history_event_view_start > 0
    }

    pub(crate) fn history_event_has_next(&self) -> bool {
        self.history_event_view_start + HISTORY_EVENT_VISIBLE_ROWS < self.history_event_items.len()
    }

    pub(crate) fn history_event_visible_range(&self) -> Option<(usize, usize, usize)> {
        let visible = self.history_event_visible_items();
        (!visible.is_empty()).then_some((
            self.history_event_view_start + 1,
            self.history_event_view_start + visible.len(),
            self.history_event_items.len(),
        ))
    }

    pub(crate) fn history_event_show_previous(&mut self) {
        self.history_event_view_start = self
            .history_event_view_start
            .saturating_sub(HISTORY_EVENT_VISIBLE_ROWS);
    }

    pub(crate) fn history_event_show_next(&mut self) {
        if self.history_event_has_next() {
            self.history_event_view_start = self
                .history_event_view_start
                .saturating_add(HISTORY_EVENT_VISIBLE_ROWS);
        }
    }

    pub(crate) fn reload_history_event(&mut self) {
        if let Some(article_id) = self.history_event_article_id.clone() {
            self.begin_history_event_refresh_for_article(&article_id, true);
        }
    }

    pub(crate) fn history_event_id(&self) -> Option<&str> {
        self.history_event_id.as_deref()
    }

    pub(crate) fn history_event_complete(&self) -> bool {
        self.history_event_session
            .as_ref()
            .is_some_and(siftivra_core::archive::Session::is_complete)
    }

    pub(crate) fn history_event_busy(&self) -> bool {
        matches!(self.status, FeedStatus::HistoryEventLoading)
    }

    /// Reports whether the current event session can request another page.
    /// Preloaded offline fixture rows have no session and must not expose a
    /// button whose handler would have no effect.
    pub(crate) fn history_event_can_load_next(&self) -> bool {
        self.history_event_session.is_some()
            && !self.history_event_complete()
            && !self.history_event_busy()
            && !self.history_event_reload_required
    }

    fn spawn_history_event_request<F>(
        &mut self,
        base_url: String,
        request: ArchiveRequest,
        loader: F,
        control: Option<RemoteTransportControl>,
    ) where
        F: FnOnce(String, ArticleEventRequest) -> Result<ArticleEventPage, HistoryEventLoadError>
            + Send
            + 'static,
    {
        let Some(session) = self.history_event_session.as_ref() else {
            self.set_history_event_error("history event session is unavailable".into());
            return;
        };
        let Some(event_id) = self.history_event_id.clone() else {
            self.fail_history_event_request(&request, "history event id is unavailable".into());
            return;
        };
        let expected_identity =
            session
                .identity()
                .map(|identity| siftivra_contract::ArticleEventIdentity {
                    canonical_event_id: identity.canonical_id.clone(),
                    registered_at: identity.registered_at_ms,
                });
        let http_request = ArticleEventRequest {
            event_id,
            after: request.after.clone(),
            expected_identity,
        };
        let Some(ticket) = self.refresh.start() else {
            self.fail_history_event_request(&request, "refresh sequence exhausted".into());
            return;
        };
        self.status = FeedStatus::HistoryEventLoading;
        let failure_request = request.clone();
        let operation: RemoteWorkerOperation = Box::new(move || {
            let result = loader(base_url.clone(), http_request);
            RemotePayload::HistoryEvent {
                base_url,
                request,
                result,
            }
        });
        self.queue_remote_worker(
            ticket,
            RemoteRequestKind::HistoryEvent(failure_request),
            operation,
            control,
        );
    }

    pub(crate) fn apply_history_event_result(
        &mut self,
        base_url: String,
        request: ArchiveRequest,
        result: Result<ArticleEventPage, HistoryEventLoadError>,
    ) {
        if self.workspace != Workspace::History || self.history_event_session.is_none() {
            return;
        }
        let scope_matches = self.history_event_endpoint().as_deref() == Ok(base_url.as_str());
        if !scope_matches {
            self.fail_history_event_request(
                &request,
                "history event endpoint changed; search again".to_owned(),
            );
            return;
        }

        if self
            .history_event_deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            self.fail_history_event_request(&request, "history event deadline elapsed".into());
            return;
        }

        let Some(session) = self.history_event_session.as_mut() else {
            return;
        };
        let result = match result {
            Ok(page) => apply_event_page(session, &request, page),
            Err(error) => {
                session.fail(&request);
                Err(error)
            }
        };
        match result {
            Ok((items, dropped_rows)) => {
                let added_no_items = items.is_empty();
                let was_at_tail = !self.history_event_has_next();
                let previous_item_count = self.history_event_items.len();
                let replacing_old_identity = self.history_event_reload_required;
                if replacing_old_identity {
                    self.history_event_items.clear();
                    self.history_event_view_start = 0;
                    self.history_event_dropped_rows = 0;
                }
                self.history_event_items.extend(items);
                self.history_event_dropped_rows =
                    self.history_event_dropped_rows.saturating_add(dropped_rows);
                if replacing_old_identity {
                    self.history_event_reload_required = false;
                } else if was_at_tail && self.history_event_items.len() > previous_item_count {
                    let current_window_end = self
                        .history_event_view_start
                        .saturating_add(HISTORY_EVENT_VISIBLE_ROWS);
                    if previous_item_count == current_window_end {
                        self.history_event_view_start = current_window_end;
                    }
                }
                self.history_event_error = None;
                self.status = FeedStatus::HistoryEventRefreshed;
                if added_no_items && !self.history_event_complete() {
                    self.history_event_empty_pages += 1;
                    if self.history_event_empty_pages < MAX_EMPTY_EVENT_PAGES {
                        self.start_next_history_event();
                    }
                } else {
                    self.history_event_empty_pages = 0;
                }
            }
            Err(error) => self.apply_history_event_error(error),
        }
    }

    fn apply_history_event_error(&mut self, error: HistoryEventLoadError) {
        if matches!(error, HistoryEventLoadError::IdentityChanged) {
            self.history_event_reload_required = true;
        }
        self.set_history_event_error(error.to_string());
    }

    pub(crate) fn fail_history_event_request(&mut self, request: &ArchiveRequest, error: String) {
        if let Some(session) = self.history_event_session.as_mut() {
            session.fail(request);
        }
        self.set_history_event_error(error);
    }

    fn set_history_event_error(&mut self, error: String) {
        self.history_event_error = Some(error.clone());
        self.status = FeedStatus::HistoryEventError(error);
    }
}

fn apply_event_page(
    session: &mut siftivra_core::archive::Session,
    request: &ArchiveRequest,
    page: ArticleEventPage,
) -> Result<(Vec<siftivra_core::feed::FeedItem>, usize), HistoryEventLoadError> {
    let ArticleEventPage {
        event_id,
        identity,
        limit,
        raw_item_count,
        rows,
        items,
        next_cursor,
        dropped_item_count,
    } = page;
    let rows = rows
        .into_iter()
        .map(|row| siftivra_core::archive::Row {
            key: row.article_key,
            visible: row.visible,
        })
        .collect::<Vec<_>>();
    let page = Page {
        requested_event_id: event_id,
        identity: Identity {
            canonical_id: identity.canonical_event_id,
            registered_at_ms: identity.registered_at,
        },
        limit,
        raw_count: raw_item_count,
        rows,
        next: next_cursor,
    };
    let previous_len = session.visible_keys().len();
    session.apply(request, page).map_err(event_page_error)?;
    let accepted_keys = session.visible_keys()[previous_len..].to_vec();
    let mut items_by_key = BTreeMap::new();
    for item in history_items(items) {
        items_by_key.entry(item.id.clone()).or_insert(item);
    }
    let items = accepted_keys
        .into_iter()
        .filter_map(|key| items_by_key.get(&key).cloned())
        .collect();
    Ok((items, dropped_item_count))
}

fn event_page_error(error: PageError) -> HistoryEventLoadError {
    match error {
        PageError::Stale => {
            HistoryEventLoadError::Request("history event response is stale".to_owned())
        }
        PageError::Invalid => HistoryEventLoadError::Request(
            "history event response failed paging validation".to_owned(),
        ),
        PageError::IdentityChanged => HistoryEventLoadError::IdentityChanged,
    }
}
