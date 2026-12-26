use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::Ordering;
use std::sync::mpsc::TryRecvError;
use std::sync::{Arc, PoisonError};

use siftivra_core::archive::Request as ArchiveRequest;

use super::{RemotePayload, RemoteTransportControl, SharedWaker, State, Ticket};
use crate::feed::FeedStatus;
use crate::persistence_lifecycle::{JoinWatch, RemoteWorkerSlots, WorkerJoin};

pub(crate) const MAX_ACTIVE_REMOTE_REQUESTS: usize =
    crate::persistence_lifecycle::MAX_REMOTE_WORKERS;

pub(crate) enum RemoteRequestKind {
    Feed,
    Sources,
    History,
    HistoryEvent(ArchiveRequest),
}

pub(crate) type RemoteWorkerOperation = Box<dyn FnOnce() -> RemotePayload + Send + 'static>;

pub(crate) struct PendingRemoteRequest {
    ticket: Ticket,
    kind: RemoteRequestKind,
    operation: RemoteWorkerOperation,
    control: Option<RemoteTransportControl>,
}

/// Owns read handles even after their result receivers are cancelled.
#[derive(Default)]
pub(crate) struct RemoteWorkers {
    slots: RemoteWorkerSlots,
    workers: Vec<WorkerJoin>,
    stopping: bool,
}

impl RemoteWorkers {
    fn reap(&mut self) {
        self.workers.retain(|worker| !worker.reap_after_terminal());
    }
}

fn wake_remote(waker: &SharedWaker) {
    let wake = waker.lock().unwrap_or_else(PoisonError::into_inner).clone();
    if let Some(wake) = wake {
        let _ = catch_unwind(AssertUnwindSafe(|| wake()));
    }
}

impl State {
    /// Starts the production History read on the shared bounded remote lane.
    pub(crate) fn begin_history_refresh(&mut self, query: impl Into<String>) {
        self.begin_node_history_refresh(query);
    }

    pub(crate) fn set_waker(&mut self, waker: rune::Waker) {
        let wake_now = {
            let mut current_waker = self
                .remote_waker
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            *current_waker = Some(waker.clone());
            self.remote_result.is_some()
                || self.pending_remote_request.is_some()
                || self.crawler_waker_ready()
        };
        if wake_now {
            waker();
        }
    }

    pub(crate) fn queue_remote_worker(
        &mut self,
        ticket: super::Ticket,
        kind: RemoteRequestKind,
        operation: RemoteWorkerOperation,
        control: Option<RemoteTransportControl>,
    ) {
        if self.remote_workers.stopping {
            return;
        }
        self.pending_remote_request = Some(PendingRemoteRequest {
            ticket,
            kind,
            operation,
            control,
        });
        self.start_pending_remote_worker();
    }

    pub(crate) fn has_remote_work(&self) -> bool {
        self.remote_result.is_some() || self.pending_remote_request.is_some()
    }

    pub(super) fn has_feed_request(&self) -> bool {
        matches!(self.remote_request_kind, Some(RemoteRequestKind::Feed))
            || self
                .pending_remote_request
                .as_ref()
                .is_some_and(|pending| matches!(pending.kind, RemoteRequestKind::Feed))
    }

    pub(crate) fn active_remote_worker_count(&self) -> usize {
        self.active_remote_workers.load(Ordering::Acquire)
    }

    pub(crate) fn cancel_remote_refresh(&mut self) {
        self.refresh.cancel();
        self.history_cache_attempt = None;
        let active = self.remote_request_kind.take();
        let pending = self
            .pending_remote_request
            .take()
            .map(|request| request.kind);
        for kind in [active, pending].into_iter().flatten() {
            if let RemoteRequestKind::HistoryEvent(request) = kind
                && let Some(session) = &mut self.history_event_session
            {
                // A cancelled page must remain retryable at the same cursor.
                session.fail(&request);
            }
        }
        if let Some(mut control) = self.remote_control.take() {
            control.cancel_and_fence();
        }
        self.remote_result = None;
        self.remote_ticket = None;
    }

    /// Stop admission and transfer all read handles to their join coordinators.
    /// Cancellation fences results without interrupting a blocking HTTP call.
    pub(crate) fn stop_remote_workers(&mut self) -> Vec<JoinWatch> {
        self.remote_workers.stopping = true;
        let active = self.active_remote_worker_count();
        if active > 0 {
            eprintln!("remote read shutdown active={active}");
        }
        self.cancel_remote_refresh();
        self.remote_workers
            .workers
            .drain(..)
            .map(|worker| {
                let watch = worker.watch();
                drop(worker);
                watch
            })
            .collect()
    }

    pub(crate) fn poll_remote(&mut self) -> bool {
        let mut changed = self.start_pending_remote_worker();
        let received = self
            .remote_result
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match received {
            Some(Ok((ticket, payload))) => {
                self.finish_current_remote_worker();
                if self.refresh.settle(ticket) {
                    self.remote_previous_status = None;
                    self.apply_remote_payload(ticket, payload);
                    changed = true;
                }
            }
            Some(Err(TryRecvError::Empty)) => {}
            Some(Err(TryRecvError::Disconnected)) => {
                let ticket = self.remote_ticket.take();
                let kind = self.remote_request_kind.take();
                self.finish_current_remote_worker();
                if ticket.is_some_and(|ticket| self.refresh.settle(ticket)) {
                    self.remote_previous_status = None;
                    self.apply_remote_worker_failure(kind);
                    changed = true;
                }
            }
            None => {}
        }
        changed = self.start_pending_remote_worker() || changed;
        changed
    }

    fn start_pending_remote_worker(&mut self) -> bool {
        self.remote_workers.reap();
        if self.remote_result.is_some()
            || self.remote_workers.stopping
            || self.active_remote_worker_count() >= MAX_ACTIVE_REMOTE_REQUESTS
        {
            return false;
        }
        let Some(pending) = self.pending_remote_request.take() else {
            return false;
        };

        let (sender, receiver) = std::sync::mpsc::channel();
        self.active_remote_workers.fetch_add(1, Ordering::AcqRel);
        self.remote_result = Some(receiver);
        self.remote_ticket = Some(pending.ticket);
        self.remote_request_kind = Some(pending.kind);
        self.remote_control = pending.control;

        let ticket = pending.ticket;
        let operation = pending.operation;
        let active = Arc::clone(&self.active_remote_workers);
        let waker = Arc::clone(&self.remote_waker);
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            active.fetch_sub(1, Ordering::AcqRel);
            wake_remote(&waker);
        });
        let spawned = WorkerJoin::spawn_remote(&self.remote_workers.slots, notify, move || {
            if let Ok(payload) = catch_unwind(AssertUnwindSafe(operation)) {
                let _ = sender.send((ticket, payload));
            }
        });
        if let Ok(worker) = spawned {
            // Joining happens on a coordinator thread. A failed coordinator
            // start leaves the handle in its slot for a later poll or shutdown.
            if !worker.begin_join() {
                wake_remote(&self.remote_waker);
            }
            self.remote_workers.workers.push(worker);
        } else {
            self.active_remote_workers.fetch_sub(1, Ordering::AcqRel);
            let ticket = self.remote_ticket.take();
            let kind = self.remote_request_kind.take();
            self.remote_result = None;
            self.remote_control = None;
            if ticket.is_some_and(|ticket| self.refresh.settle(ticket)) {
                self.remote_previous_status = None;
                self.apply_remote_worker_failure(kind);
                return true;
            }
        }
        false
    }

    fn finish_current_remote_worker(&mut self) {
        self.remote_result = None;
        self.remote_ticket = None;
        self.remote_control = None;
        self.remote_request_kind = None;
    }

    fn apply_remote_payload(&mut self, ticket: Ticket, payload: RemotePayload) {
        match payload {
            RemotePayload::NodeFeed {
                base_url,
                selected_source,
                time_range,
                result,
            } => {
                self.apply_node_feed(base_url, selected_source, time_range, result);
            }
            RemotePayload::NodeSources { base_url, result } => {
                self.apply_node_sources(base_url, result);
            }
            RemotePayload::NodeHistory {
                base_url,
                request,
                result,
            } => {
                self.apply_node_history_result(ticket, base_url, request, result);
            }
            #[cfg(test)]
            RemotePayload::Feed {
                base_url,
                selected_source,
                time_range,
                result,
            } => {
                if !self.remote_feed_scope_matches(&base_url, &selected_source, time_range) {
                    self.status =
                        FeedStatus::RemoteError("remote feed scope changed; refresh again".into());
                } else {
                    self.apply_remote_result_in_reading_scope(
                        result,
                        super::reading_scope::endpoint_reading_scope(&base_url),
                        &base_url,
                    );
                    if matches!(self.status, FeedStatus::RemoteRefreshed | FeedStatus::Stale) {
                        self.displayed_feed_time_range = Some(time_range);
                    }
                }
            }
            #[cfg(test)]
            RemotePayload::Sources { base_url, result } => {
                if !self.remote_endpoint_matches(&base_url) {
                    self.status = FeedStatus::RemoteSourcesError(
                        "source discovery scope changed; discover again".into(),
                    );
                } else {
                    self.apply_remote_sources(base_url, result);
                }
            }
            #[cfg(test)]
            RemotePayload::History {
                base_url,
                request,
                result,
            } => self.apply_history_search_request_result(ticket, base_url, request, result),
            RemotePayload::HistoryEvent {
                base_url,
                request,
                result,
            } => self.apply_history_event_result(base_url, request, result),
        }
    }

    fn apply_remote_worker_failure(&mut self, kind: Option<RemoteRequestKind>) {
        match kind {
            Some(RemoteRequestKind::Feed) => {
                self.remote_previous_status = None;
                self.status = FeedStatus::RemoteError("remote feed worker failed".into());
            }
            Some(RemoteRequestKind::Sources) => {
                self.remote_previous_status = None;
                self.status = FeedStatus::RemoteSourcesError("remote source worker failed".into());
            }
            Some(RemoteRequestKind::History) => {
                self.status = FeedStatus::HistoryError("history request worker failed".into());
            }
            Some(RemoteRequestKind::HistoryEvent(request)) => {
                self.fail_history_event_request(&request, "history event worker failed".into());
            }
            None => {}
        }
    }
}
