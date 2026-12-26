//! Explicit registered-event pages with a bounded in-memory list.

use std::collections::HashMap;
use std::time::Instant;

use siftivra_contract::{ArticleEventIdentity, ArticleEventRequest};
use siftivra_core::archive::{PageError, Request, Session};

use super::{
    EventIdentity, HistoryAdmissionError, HistoryArticle, HistoryEventPage, HistoryEventStatus,
    HistoryFailure, HistoryInput, HistoryRead, HistorySession, HistorySessionError, Pending,
    ReadError,
};
use crate::RequestId;

/// Maximum pages retained for one open event. Reload starts a new list.
pub const MAX_EVENT_PAGES: usize = 100;
/// Maximum consecutive pages without new visible articles per user action.
pub const MAX_EMPTY_EVENT_PAGES: usize = 5;

pub(super) struct EventView {
    id: String,
    session: Session,
    articles: Vec<HistoryArticle>,
    pages: usize,
    dropped: usize,
}

impl EventView {
    pub(super) fn id(&self) -> &str {
        &self.id
    }

    fn new(id: &str) -> Option<Self> {
        Some(Self {
            id: id.to_owned(),
            session: Session::new(id.to_owned())?,
            articles: Vec::new(),
            pages: 0,
            dropped: 0,
        })
    }

    fn request(&mut self) -> Option<(Request, ArticleEventRequest)> {
        let request = self.session.start()?;
        let expected_identity = self
            .session
            .identity()
            .map(|identity| ArticleEventIdentity {
                canonical_event_id: identity.canonical_id.clone(),
                registered_at: identity.registered_at_ms,
            });
        let wire = ArticleEventRequest {
            event_id: request.event_id.clone(),
            after: request.after.clone(),
            expected_identity,
        };
        Some((request, wire))
    }

    fn apply(
        &mut self,
        request: &Request,
        result: HistoryEventPage,
    ) -> Result<usize, HistoryFailure> {
        let mut articles = HashMap::new();
        for article in result.articles {
            articles
                .entry(article.item.article_key.clone())
                .or_insert(article);
        }
        // A visible raw key must have a corresponding projected article.
        if result.page.rows.iter().any(|row| {
            row.visible
                && row
                    .key
                    .as_ref()
                    .is_none_or(|key| !articles.contains_key(key))
        }) {
            self.session.fail(request);
            return Err(HistoryFailure::InvalidResponse);
        }
        let previous = self.session.visible_keys().len();
        self.session
            .apply(request, result.page)
            .map_err(|error| match error {
                PageError::IdentityChanged => HistoryFailure::EventIdentityChanged,
                PageError::Stale | PageError::Invalid => HistoryFailure::InvalidResponse,
            })?;
        for key in &self.session.visible_keys()[previous..] {
            if let Some(article) = articles.remove(key) {
                self.articles.push(article);
            }
        }
        self.pages += 1;
        self.dropped = self.dropped.saturating_add(result.dropped_item_count);
        Ok(self.session.visible_keys().len() - previous)
    }

    fn has_next(&self) -> bool {
        self.pages > 0 && self.pages < MAX_EVENT_PAGES && !self.session.is_complete()
    }

    pub(super) fn cancel(&mut self, attempt: &EventAttempt) {
        self.session.fail(&attempt.request);
    }
}

pub(super) struct EventAttempt {
    request: Request,
    replacement: Option<EventView>,
    deadline: Instant,
    empty_pages: usize,
}

impl EventAttempt {
    pub(super) fn is_replacement(&self) -> bool {
        self.replacement.is_some()
    }

    fn replacement_id(&self) -> Option<&str> {
        self.replacement.as_ref().map(|view| view.id.as_str())
    }
}

impl HistorySession {
    /// Opens an event only when its registered ID occurs in the accepted search.
    pub fn open_event(&mut self, event_id: &str) -> Result<RequestId, HistorySessionError> {
        self.connected()?;
        if self.pending.is_some() {
            return Err(HistorySessionError::EventBusy);
        }
        let registered = self.search_page().is_some_and(|page| {
            page.articles
                .iter()
                .any(|article| article.item.event_id.as_deref() == Some(event_id))
        });
        if !registered {
            return Err(HistorySessionError::EventNotRegistered);
        }
        let view = EventView::new(event_id).ok_or(HistorySessionError::EventNotRegistered)?;
        self.start_event(Some(view))
    }

    /// Continues from the last accepted cursor. Empty pages can be followed automatically.
    pub fn next_event_page(&mut self) -> Result<RequestId, HistorySessionError> {
        self.connected()?;
        if self.pending.is_some() {
            return Err(HistorySessionError::EventBusy);
        }
        let view = self.event.as_ref().ok_or(HistorySessionError::NoEvent)?;
        if self.event_status == HistoryEventStatus::ReloadRequired {
            return Err(HistorySessionError::ReloadRequired);
        }
        if view.pages >= MAX_EVENT_PAGES && !view.session.is_complete() {
            return Err(HistorySessionError::EventCapacity);
        }
        if !view.has_next() {
            return Err(HistorySessionError::EventComplete);
        }
        self.start_event(None)
    }

    /// Reloads from the first page. The old list remains visible until success.
    pub fn reload_event(&mut self) -> Result<RequestId, HistorySessionError> {
        self.connected()?;
        if self.pending.is_some() {
            return Err(HistorySessionError::EventBusy);
        }
        let id = &self.event.as_ref().ok_or(HistorySessionError::NoEvent)?.id;
        let view = EventView::new(id).ok_or(HistorySessionError::EventNotRegistered)?;
        self.start_event(Some(view))
    }

    fn start_event(
        &mut self,
        replacement: Option<EventView>,
    ) -> Result<RequestId, HistorySessionError> {
        self.start_event_until(replacement, None, 0)
    }

    fn start_event_until(
        &mut self,
        mut replacement: Option<EventView>,
        deadline: Option<Instant>,
        empty_pages: usize,
    ) -> Result<RequestId, HistorySessionError> {
        let connection = self
            .connection
            .as_ref()
            .ok_or(HistorySessionError::ConnectionRequired)?;
        let view = replacement
            .as_mut()
            .or(self.event.as_mut())
            .ok_or(HistorySessionError::NoEvent)?;
        let (request, wire) = view.request().ok_or(HistorySessionError::EventComplete)?;
        let (id, deadline) =
            match self
                .client
                .history_with_deadline(connection, HistoryInput::Event(wire), deadline)
            {
                Ok(accepted) => accepted,
                Err(error) => {
                    view.session.fail(&request);
                    return Err(HistorySessionError::Admission(error));
                }
            };
        self.pending = Some(Pending::Event(
            id,
            Box::new(EventAttempt {
                request,
                replacement,
                deadline,
                empty_pages,
            }),
        ));
        Ok(id)
    }

    pub(super) fn apply_event(
        &mut self,
        mut attempt: EventAttempt,
        result: Result<HistoryRead, HistoryFailure>,
    ) {
        let Some(view) = attempt.replacement.as_mut().or(self.event.as_mut()) else {
            self.event_status = HistoryEventStatus::Failed(HistoryFailure::InvalidResponse);
            return;
        };
        let outcome = match result {
            Ok(HistoryRead::Event(page)) => view.apply(&attempt.request, page),
            Ok(_) => {
                view.session.fail(&attempt.request);
                Err(HistoryFailure::InvalidResponse)
            }
            Err(error) => {
                view.session.fail(&attempt.request);
                Err(error)
            }
        };
        match outcome {
            Ok(added) => {
                if let Some(replacement) = attempt.replacement {
                    self.event = Some(replacement);
                }
                let view = self.event.as_ref().expect("accepted event view");
                if !view.session.is_complete() && view.pages >= MAX_EVENT_PAGES {
                    self.event_status = HistoryEventStatus::Capacity;
                } else if added > 0 || !view.has_next() {
                    self.event_status = HistoryEventStatus::Ready;
                } else {
                    let empty_pages = attempt.empty_pages + 1;
                    if empty_pages >= MAX_EMPTY_EVENT_PAGES {
                        self.event_status = HistoryEventStatus::Continue;
                    } else {
                        self.event_status = HistoryEventStatus::Ready;
                        if let Err(error) =
                            self.start_event_until(None, Some(attempt.deadline), empty_pages)
                        {
                            self.event_status =
                                HistoryEventStatus::Failed(continuation_failure(error));
                        }
                    }
                }
            }
            Err(error) => {
                // A failed first page for a different event cannot display the
                // previous event under the new ID. A same-event reload keeps it.
                let same_event = attempt.replacement.as_ref().is_none_or(|replacement| {
                    self.event
                        .as_ref()
                        .is_some_and(|old| old.id == replacement.id)
                });
                if let Some(replacement) = attempt.replacement
                    && self
                        .event
                        .as_ref()
                        .is_none_or(|old| old.id != replacement.id)
                {
                    self.event = Some(replacement);
                }
                self.event_status = if error == HistoryFailure::EventIdentityChanged
                    || (same_event && self.event_status == HistoryEventStatus::ReloadRequired)
                {
                    HistoryEventStatus::ReloadRequired
                } else {
                    HistoryEventStatus::Failed(error)
                };
            }
        }
    }

    pub fn event_status(&self) -> HistoryEventStatus {
        if self.closed {
            HistoryEventStatus::Closed
        } else if matches!(self.pending, Some(Pending::Event(..))) {
            HistoryEventStatus::Loading
        } else if self.search_is_changing() {
            HistoryEventStatus::Idle
        } else {
            self.event_status
        }
    }

    /// A pending replacement can be cancelled, but its predecessor must not
    /// appear as the requested event while the request is in flight.
    fn visible_event(&self) -> Option<&EventView> {
        let view = self.event.as_ref()?;
        if self.search_is_changing() {
            return None;
        }
        if let Some(Pending::Event(_, attempt)) = &self.pending
            && attempt.replacement_id().is_some_and(|id| id != view.id)
        {
            return None;
        }
        Some(view)
    }

    pub fn event_articles(&self) -> &[HistoryArticle] {
        self.visible_event().map_or(&[], |view| &view.articles)
    }

    pub fn event_id(&self) -> Option<&str> {
        self.visible_event().map(|view| view.id.as_str())
    }

    pub fn event_identity(&self) -> Option<&EventIdentity> {
        self.visible_event()
            .and_then(|view| view.session.identity())
    }

    pub fn event_has_next(&self) -> bool {
        self.event_status != HistoryEventStatus::ReloadRequired
            && self.visible_event().is_some_and(EventView::has_next)
    }

    pub fn event_page_count(&self) -> usize {
        self.visible_event().map_or(0, |view| view.pages)
    }

    pub fn event_dropped_item_count(&self) -> usize {
        self.visible_event().map_or(0, |view| view.dropped)
    }
}

/// Maps a refused continuation to the same failure shown for a worker result.
fn continuation_failure(error: HistorySessionError) -> HistoryFailure {
    match error {
        HistorySessionError::Admission(HistoryAdmissionError::Read(ReadError::DeadlineElapsed)) => {
            HistoryFailure::Timeout
        }
        HistorySessionError::Admission(HistoryAdmissionError::Read(ReadError::RetryAfter(
            delay,
        ))) => HistoryFailure::RetryAfter(delay),
        HistorySessionError::Admission(HistoryAdmissionError::Request(_)) => {
            HistoryFailure::InvalidResponse
        }
        _ => HistoryFailure::Transport,
    }
}
