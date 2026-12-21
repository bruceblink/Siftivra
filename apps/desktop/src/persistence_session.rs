use std::sync::Arc;

use siftivra_core::reading::ArticleKey;
use siftivra_storage::StorageScope;

use crate::history_persistence_worker;
use crate::key_provider::StorageKeyProvider;
use crate::reading_persistence_worker;
use crate::state::State;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PersistenceState {
    SessionOnly,
    Unlocking,
    Unlocked,
    Locked,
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
                    self.mark_reading_persistence_ready();
                    changed = true;
                }
                reading_persistence_worker::Event::WriteApplied => {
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
                    self.reading_pending_overrides.clear();
                    self.mark_persistence_unavailable();
                    changed = true;
                }
                reading_persistence_worker::Event::Error(error) => {
                    self.reading_persistence_error = Some(error);
                    self.reading_hydration_pending = false;
                    self.reading_pending_overrides.clear();
                    self.mark_persistence_unavailable();
                    changed = true;
                }
            }
        }
        changed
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
        if self.persistence_provider.is_some()
            && matches!(
                self.persistence_state,
                PersistenceState::Unlocking | PersistenceState::Unlocked
            )
        {
            self.persistence_state = PersistenceState::Unavailable;
            self.rollover_persistence_session();
        }
    }

    fn update_persistence_state(&mut self) {
        if self.persistence_state == PersistenceState::Unlocking
            && self.reading_persistence_ready
            && self.history_persistence_ready
        {
            self.persistence_state = PersistenceState::Unlocked;
        }
    }

    pub(crate) fn lock_persistence(&mut self) {
        if self.persistence_state == PersistenceState::SessionOnly {
            return;
        }
        self.persistence_state = PersistenceState::Locked;
        self.rollover_persistence_session();
    }

    pub(crate) fn unlock_persistence(&mut self) -> bool {
        if !matches!(
            self.persistence_state,
            PersistenceState::Locked | PersistenceState::Unavailable
        ) || !self.persistence_workers_quiesced()
        {
            return false;
        }
        let Some(path) = self.persistence_path.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return false;
        };
        let Some(provider) = self.persistence_provider.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return false;
        };
        let Some(notify) = self.persistence_notify.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return false;
        };
        self.start_persistence_workers(path, provider, notify)
    }

    pub(crate) fn start_persistence_workers(
        &mut self,
        path: std::path::PathBuf,
        provider: Arc<dyn StorageKeyProvider>,
        notify: reading_persistence_worker::Notify,
    ) -> bool {
        if !self.persistence_workers_quiesced() {
            return false;
        }
        self.persistence_state = PersistenceState::Unlocking;
        self.reading_persistence_ready = false;
        self.history_persistence_ready = false;
        let scope = StorageScope::new("desktop", "v1", "local", "default", "reading")
            .expect("desktop reading storage scope is valid");
        self.reading_persistence = Some(reading_persistence_worker::spawn(
            path.clone(),
            scope,
            Arc::clone(&provider),
            Arc::clone(&notify),
            self.persistence_generation,
        ));
        self.reading_hydration_pending = true;
        true
    }

    fn start_history_persistence_if_needed(&mut self) {
        if self.persistence_provider.is_none()
            || self.history_persistence.is_some()
            || self.persistence_state != PersistenceState::Unlocking
        {
            return;
        }
        let Some(path) = self.persistence_path.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return;
        };
        let Some(provider) = self.persistence_provider.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return;
        };
        let Some(notify) = self.persistence_notify.clone() else {
            self.persistence_state = PersistenceState::Unavailable;
            return;
        };
        self.setup_history_persistence(path, provider, notify);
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
