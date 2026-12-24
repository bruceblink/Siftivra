use std::sync::Arc;

use siftivra_core::reading::ArticleKey;

use crate::history_persistence_worker;
use crate::reading_persistence_worker;
use crate::state::{PendingQuitState, State};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PersistenceState {
    SessionOnly,
    /// Persistence workers are opening the selected plain SQLite database.
    Starting,
    /// Both persistence workers are ready for bounded reads and writes.
    Ready,
    Unavailable,
}

impl State {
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
            match event.event {
                reading_persistence_worker::Event::Hydrated(records) => {
                    for (scope, article_key, status) in records {
                        if self
                            .reading_pending_updates
                            .contains_key(&(scope.clone(), article_key.clone()))
                        {
                            continue;
                        }
                        if let Some(article) = ArticleKey::new(article_key) {
                            self.reading_store.set(scope, article, status);
                        }
                    }
                    changed = true;
                }
                reading_persistence_worker::Event::Ready => {
                    self.reading_persistence_error = None;
                    self.reading_hydration_pending = false;
                    self.mark_reading_persistence_ready();
                    changed = true;
                }
                reading_persistence_worker::Event::WriteApplied { mutation_id } => {
                    changed |= self.acknowledge_reading_update(mutation_id);
                }
                reading_persistence_worker::Event::WriteFailed { mutation_id, error } => {
                    self.reading_persistence_error =
                        Some(format!("{error} (update {mutation_id})"));
                    self.mark_persistence_unavailable();
                    changed = true;
                }
                reading_persistence_worker::Event::Stopped => {
                    if self
                        .reading_persistence
                        .as_ref()
                        .is_some_and(reading_persistence_worker::Handle::is_terminated)
                    {
                        self.reading_persistence = None;
                        self.reading_persistence_stop_pending = false;
                    } else {
                        self.reading_persistence_stop_pending = true;
                    }
                    self.reading_persistence_error =
                        Some("reading persistence worker stopped".to_owned());
                    self.reading_hydration_pending = false;
                    self.mark_persistence_unavailable();
                    changed = true;
                }
                reading_persistence_worker::Event::Error(error) => {
                    self.reading_persistence_error = Some(error);
                    self.reading_hydration_pending = false;
                    self.mark_persistence_unavailable();
                    changed = true;
                }
            }
        }
        changed |= self.queue_pending_reading_updates();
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

    fn queue_pending_reading_updates(&mut self) -> bool {
        let worker_stopped = {
            let Some(worker) = self.reading_persistence.as_ref().filter(|worker| {
                worker.generation() == self.persistence_generation
                    && !self.reading_persistence_stop_pending
                    && self.persistence_state == PersistenceState::Ready
            }) else {
                return false;
            };
            let generation = worker.generation();
            let mut worker_stopped = false;
            for ((scope, article_key), update) in &mut self.reading_pending_updates {
                if update.queued_generation == Some(generation) {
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
                    Err(reading_persistence_worker::SendError::QueueFull) => break,
                    Err(reading_persistence_worker::SendError::WorkerStopped) => {
                        worker_stopped = true;
                        break;
                    }
                }
            }
            worker_stopped
        };
        if worker_stopped {
            self.reading_persistence_error =
                Some("reading persistence worker stopped before retry".to_owned());
            self.mark_persistence_unavailable();
        }
        worker_stopped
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
            PersistenceState::Starting | PersistenceState::Ready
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
