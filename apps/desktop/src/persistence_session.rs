use std::sync::Arc;

use siftivra_core::reading::ArticleKey;

use crate::history_persistence_worker;
use crate::reading_persistence_worker;
use crate::state::{PendingQuitState, State};

#[path = "persistence_session/events.rs"]
mod events;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PersistenceState {
    SessionOnly,
    /// Persistence workers are opening the selected plain SQLite database.
    Starting,
    /// Both persistence workers are ready for bounded reads and writes.
    Ready,
    /// The Outbox is durable, while the paired main database is unavailable.
    OutboxOnly,
    Unavailable,
}

impl State {
    pub(crate) fn reading_persistence_activity_suffix(&self) -> String {
        self.reading_persistence_activity
            .as_deref()
            .map(|activity| format!(" · {activity}"))
            .unwrap_or_default()
    }

    pub(crate) fn poll_reading_persistence(&mut self) -> bool {
        let mut changed = false;
        let current_worker_terminated = self
            .reading_persistence
            .as_ref()
            .filter(|worker| {
                worker.generation() == self.persistence_generation
                    && self.reading_persistence_stop_pending
            })
            .is_some_and(reading_persistence_worker::Handle::is_terminated);
        let stale_worker_terminated = self
            .reading_persistence
            .as_ref()
            .filter(|worker| worker.generation() != self.persistence_generation)
            .is_some_and(reading_persistence_worker::Handle::is_terminated);
        if current_worker_terminated || stale_worker_terminated {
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
                    self.reading_persistence_stop_pending = true;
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
                    && self
                        .reading_persistence
                        .as_ref()
                        .is_some_and(reading_persistence_worker::Handle::is_terminated)
                {
                    self.reading_persistence = None;
                    self.reading_persistence_stop_pending = false;
                    changed = true;
                }
                continue;
            }
            changed |= self.apply_reading_persistence_event(event.event);
        }
        changed |= self.queue_pending_reading_updates();
        changed |= self.queue_reading_scope_hydration();
        changed
    }

    fn acknowledge_reading_update(&mut self, mutation_id: u64) -> bool {
        let mutation_key = self
            .reading_pending_updates
            .iter()
            .find(|(_, update)| update.mutation_id == mutation_id)
            .map(|(key, _)| key.clone());
        mutation_key.is_some_and(|key| self.reading_pending_updates.remove(&key).is_some())
    }

    fn mark_reading_update_durably_queued(&mut self, mutation_id: u64) {
        if let Some(update) = self
            .reading_pending_updates
            .values_mut()
            .find(|update| update.mutation_id == mutation_id)
        {
            update.durably_queued = true;
            update.admission_unknown = false;
        }
    }

    fn rollback_rejected_reading_update(&mut self, mutation_id: u64) {
        let key = self
            .reading_pending_updates
            .iter()
            .find(|(_, update)| {
                update.mutation_id == mutation_id
                    && !update.durably_queued
                    && !update.admission_unknown
            })
            .map(|(key, _)| key.clone());
        if let Some((scope, article_key)) = key
            && let Some(update) = self
                .reading_pending_updates
                .remove(&(scope.clone(), article_key.clone()))
            && let Some(article) = ArticleKey::new(article_key)
        {
            self.reading_store
                .set(scope, article, update.previous_status);
        }
    }

    pub(crate) fn retry_unknown_reading_writes(&mut self) -> bool {
        if self.reading_unknown_operation_ids.is_empty() {
            return false;
        }
        let Some(worker) = self.reading_persistence.as_ref().filter(|worker| {
            worker.generation() == self.persistence_generation
                && !self.reading_persistence_stop_pending
        }) else {
            return false;
        };
        match worker.try_retry_unknowns() {
            Ok(()) => {
                self.reading_persistence_error = None;
                self.reading_persistence_activity =
                    Some("Retrying the original reading operation".to_owned());
                true
            }
            Err(reading_persistence_worker::SendError::QueueFull) => {
                self.reading_persistence_error =
                    Some("reading persistence queue is full".to_owned());
                false
            }
            Err(reading_persistence_worker::SendError::WorkerStopped) => {
                self.reading_persistence_error =
                    Some("reading persistence worker stopped before retry".to_owned());
                false
            }
        }
    }

    fn remove_reading_outbox_pending(&mut self, operation_id: &str) -> bool {
        let key = self
            .reading_outbox_pending
            .iter()
            .find(|(_, pending)| pending.operation_id == operation_id)
            .map(|(key, _)| key.clone());
        key.is_some_and(|key| self.reading_outbox_pending.remove(&key).is_some())
    }

    fn apply_replayed_reading_state(
        &mut self,
        pending: crate::reading_persistence::ReadingOutboxPending,
    ) -> bool {
        let key = (pending.scope.clone(), pending.article_key.clone());
        let had_pending = self.remove_reading_outbox_pending(&pending.operation_id);
        if let Some(update) = self.reading_pending_updates.get(&key) {
            if update.durably_queued && update.status == pending.status {
                self.reading_pending_updates.remove(&key);
            } else {
                return had_pending;
            }
        }
        let Some(article) = ArticleKey::new(pending.article_key) else {
            return had_pending;
        };
        self.reading_store
            .set(pending.scope, article, pending.status);
        true
    }

    fn queue_pending_reading_updates(&mut self) -> bool {
        let (worker_stopped, queue_full) = {
            let Some(worker) = self.reading_persistence.as_ref().filter(|worker| {
                worker.generation() == self.persistence_generation
                    && !self.reading_persistence_stop_pending
                    && matches!(
                        self.persistence_state,
                        PersistenceState::Ready | PersistenceState::OutboxOnly
                    )
            }) else {
                return false;
            };
            let generation = worker.generation();
            let mut worker_stopped = false;
            let mut queue_full = false;
            for ((scope, article_key), update) in &mut self.reading_pending_updates {
                if update.durably_queued
                    || update.admission_unknown
                    || update.queued_generation == Some(generation)
                {
                    continue;
                }
                match worker.try_set(
                    scope.clone(),
                    article_key.clone(),
                    update.status,
                    update.updated_at_ms,
                    update.mutation_id,
                ) {
                    Ok(()) => update.queued_generation = Some(generation),
                    Err(reading_persistence_worker::SendError::QueueFull) => {
                        queue_full = true;
                        break;
                    }
                    Err(reading_persistence_worker::SendError::WorkerStopped) => {
                        worker_stopped = true;
                        break;
                    }
                }
            }
            (worker_stopped, queue_full)
        };
        if queue_full {
            self.reading_persistence_error = Some("reading persistence queue is full".to_owned());
        }
        if worker_stopped {
            self.reading_persistence_error =
                Some("reading persistence worker stopped before retry".to_owned());
            self.mark_persistence_unavailable();
        }
        worker_stopped || queue_full
    }

    pub(crate) fn persistence_workers_quiesced(&self) -> bool {
        self.reading_persistence.is_none() && self.history_persistence.is_none()
    }

    pub(crate) fn mark_reading_persistence_ready(&mut self) {
        self.reading_persistence_ready = true;
        self.start_history_persistence_if_needed();
        self.update_persistence_state();
    }

    pub(crate) fn mark_history_persistence_ready(&mut self) {
        self.history_persistence_ready = true;
        self.update_persistence_state();
    }

    pub(crate) fn mark_persistence_unavailable(&mut self) {
        if matches!(
            self.persistence_state,
            PersistenceState::Starting | PersistenceState::Ready | PersistenceState::OutboxOnly
        ) {
            self.persistence_state = PersistenceState::Unavailable;
            self.rollover_persistence_session();
        }
    }

    fn update_persistence_state(&mut self) {
        if self.persistence_state == PersistenceState::Starting
            && self.reading_persistence_ready
            && self.history_persistence_ready
        {
            self.persistence_state = PersistenceState::Ready;
            self.queue_pending_reading_updates();
        }
    }

    pub(crate) fn start_persistence_workers(
        &mut self,
        path: std::path::PathBuf,
        notify: reading_persistence_worker::Notify,
    ) -> bool {
        if !self.persistence_workers_quiesced() {
            return false;
        }
        self.persistence_state = PersistenceState::Starting;
        self.reading_persistence_ready = false;
        self.history_persistence_ready = false;
        self.reading_persistence = Some(reading_persistence_worker::spawn(
            path.clone(),
            self.reading_scope.clone(),
            Arc::clone(&notify),
            self.persistence_generation,
        ));
        self.reading_hydration_pending = true;
        true
    }

    /// Restarts explicitly configured plain SQLite workers after a visible
    /// open or runtime failure. This action is user initiated and only runs
    /// after the previous worker generation has fully stopped.
    pub(crate) fn retry_persistence(&mut self) -> bool {
        if self.persistence_state != PersistenceState::Unavailable
            || !self.persistence_workers_quiesced()
        {
            return false;
        }
        let Some(path) = self.persistence_path.clone() else {
            return false;
        };
        let Some(notify) = self.persistence_notify.clone() else {
            return false;
        };
        self.reading_persistence_error = None;
        self.history_persistence_error = None;
        let started = self.start_persistence_workers(path, notify);
        if started && let PendingQuitState::DecisionRequired { reason } = self.pending_quit {
            self.reset_quit_admission_deadline();
            self.pending_quit = PendingQuitState::Saving {
                reason,
                quit_reissue_sent: false,
            };
        }
        started
    }

    fn start_history_persistence_if_needed(&mut self) {
        if self.history_persistence.is_some()
            || self.persistence_state != PersistenceState::Starting
        {
            return;
        }
        let Some(path) = self.persistence_path.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return;
        };
        let Some(notify) = self.persistence_notify.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return;
        };
        self.setup_history_persistence(path, notify);
    }

    pub(crate) fn rollover_persistence_session(&mut self) -> u64 {
        for update in self.reading_pending_updates.values_mut() {
            if update.queued_generation.is_some() && !update.durably_queued {
                // A previous worker may have committed before its event was observed.
                update.admission_unknown = true;
                self.reading_persistence_error = Some(
                    "Reading admission was not confirmed before the worker stopped".to_owned(),
                );
            }
        }
        self.persistence_generation = self
            .persistence_generation
            .checked_add(1)
            .expect("persistence generation exhausted");
        self.reading_hydration_pending = false;
        self.history_persistence_enabled = false;
        self.history_pending_snapshot = None;
        self.reading_persistence_stop_pending = false;
        self.history_persistence_stop_pending = false;
        self.reading_persistence_ready = false;
        self.history_persistence_ready = false;
        if let Some(worker) = &self.reading_persistence {
            match worker.try_stop() {
                Ok(()) => self.reading_persistence_stop_pending = true,
                Err(reading_persistence_worker::SendError::WorkerStopped) => {
                    self.reading_persistence_stop_pending = true;
                }
                Err(reading_persistence_worker::SendError::QueueFull) => {}
            }
        }
        if let Some(worker) = &self.history_persistence {
            match worker.try_stop() {
                Ok(()) => self.history_persistence_stop_pending = true,
                Err(history_persistence_worker::SendError::WorkerStopped) => {
                    self.history_persistence_stop_pending = true;
                }
                Err(history_persistence_worker::SendError::QueueFull) => {}
            }
        }
        self.persistence_generation
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use siftivra_core::reading::ReadingStatus;

    #[test]
    fn older_write_ack_does_not_clear_a_newer_same_key_update() {
        let mut state = State {
            persistence_path: Some("unused-test-path".into()),
            persistence_state: PersistenceState::Unavailable,
            ..State::default()
        };
        assert!(state.set_reading_status("article", ReadingStatus::Saved));
        assert!(state.set_reading_status("article", ReadingStatus::Hidden));
        let key = (state.reading_scope.clone(), "article".to_owned());
        let newer_mutation_id = state.reading_pending_updates[&key].mutation_id;

        assert!(!state.acknowledge_reading_update(newer_mutation_id - 1));
        assert_eq!(
            state.reading_pending_updates[&key].mutation_id,
            newer_mutation_id
        );
        assert_eq!(
            state.reading_pending_updates[&key].status,
            ReadingStatus::Hidden
        );
        assert!(state.acknowledge_reading_update(newer_mutation_id));
        assert!(state.reading_pending_updates.is_empty());
    }
}
