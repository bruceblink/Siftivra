use siftivra_api::RemoteNodeIdentity;
use siftivra_core::reading::{ArticleKey, ReadingScope, ReadingStatus};

use crate::reading_persistence_worker;
use crate::state::{MAX_PENDING_READING_UPDATES, PendingQuitState, PendingReadingUpdate, State};

const LOCAL_NODE_SCOPE: &str = "desktop";
const REMOTE_NODE_SCOPE_PREFIX: &str = "desktop-endpoint-v1:";
const HEX: &[u8; 16] = b"0123456789abcdef";

pub(crate) fn local_reading_scope() -> ReadingScope {
    ReadingScope::new(LOCAL_NODE_SCOPE, "local", "default").expect("desktop reading scope is valid")
}

/// Separates reported nodes at the same service address without storing the URL.
pub(crate) fn node_reading_scope(identity: &RemoteNodeIdentity) -> ReadingScope {
    ReadingScope::new(identity.scope_key(), "local", "default")
        .expect("validated node identity produces a valid reading scope")
}

pub(crate) struct ScopeHydrationRequest {
    pub(crate) request_id: u64,
    pub(crate) scope: ReadingScope,
    queued_generation: Option<u64>,
    mutation_sequence: u64,
}

/// Gives a remote service a stable, bounded node scope without storing its URL.
pub(crate) fn endpoint_reading_scope(base_url: &str) -> ReadingScope {
    let endpoint_hash = ring::digest::digest(&ring::digest::SHA256, base_url.as_bytes());
    let mut node_scope = String::with_capacity(REMOTE_NODE_SCOPE_PREFIX.len() + 64);
    node_scope.push_str(REMOTE_NODE_SCOPE_PREFIX);
    for byte in endpoint_hash.as_ref() {
        node_scope.push(HEX[(byte >> 4) as usize] as char);
        node_scope.push(HEX[(byte & 0x0f) as usize] as char);
    }
    ReadingScope::new(node_scope, "local", "default")
        .expect("hashed desktop endpoint reading scope is valid")
}

impl State {
    pub(crate) fn reading_status(&self, article_id: &str) -> ReadingStatus {
        let Some(article) = ArticleKey::new(article_id.to_owned()) else {
            return ReadingStatus::Unread;
        };
        self.reading_store.status(&self.reading_scope, &article)
    }

    pub(crate) fn use_local_reading_scope(&mut self) {
        self.clear_feed_new_items();
        self.use_reading_scope(local_reading_scope());
    }

    pub(crate) fn use_endpoint_reading_scope(&mut self, base_url: &str) {
        self.use_reading_scope(endpoint_reading_scope(base_url));
    }

    pub(crate) fn use_reading_scope(&mut self, scope: ReadingScope) {
        if self.reading_scope == scope {
            return;
        }
        self.reading_scope = scope.clone();
        self.request_reading_scope_hydration(scope);
        self.selected_item = None;
        self.feed_scroll_anchor = None;
        self.feed_scroll_anchor_id = None;
        self.feed_scroll_offset = 0.0;
        self.feed_scroll_restore = None;
        self.feed_scroll_scope.clear();
    }

    /// Replaces any older scope request. The bounded worker processes it in
    /// order with writes; a full queue is retried during the next poll.
    pub(crate) fn request_reading_scope_hydration(&mut self, scope: ReadingScope) {
        self.reading_scope_hydration = None;
        if self.persistence_path.is_none() && self.reading_persistence.is_none() {
            return;
        }
        let request_id = self.next_reading_scope_hydration_id;
        let Some(next) = request_id.checked_add(1) else {
            self.reading_persistence_error = Some("reading hydration sequence exhausted".into());
            return;
        };
        self.next_reading_scope_hydration_id = next;
        self.reading_scope_hydration = Some(ScopeHydrationRequest {
            request_id,
            scope,
            queued_generation: None,
            mutation_sequence: self.next_reading_mutation_id,
        });
        self.queue_reading_scope_hydration();
    }

    pub(crate) fn queue_reading_scope_hydration(&mut self) -> bool {
        if self.persistence_state != super::PersistenceState::Ready {
            return false;
        }
        let Some(worker) = self.reading_persistence.as_ref().filter(|worker| {
            worker.generation() == self.persistence_generation
                && !self.reading_persistence_stop_pending
        }) else {
            return false;
        };
        let Some(request) = self.reading_scope_hydration.as_mut() else {
            return false;
        };
        if self
            .reading_pending_updates
            .keys()
            .any(|(scope, _)| scope == &request.scope)
        {
            return false;
        }
        if request.queued_generation == Some(worker.generation()) {
            return false;
        }
        match worker.try_hydrate_scope(request.request_id, request.scope.clone()) {
            Ok(()) => {
                request.queued_generation = Some(worker.generation());
                request.mutation_sequence = self.next_reading_mutation_id;
                true
            }
            Err(reading_persistence_worker::SendError::QueueFull) => false,
            Err(reading_persistence_worker::SendError::WorkerStopped) => {
                self.reading_persistence_error =
                    Some("reading scope hydration worker stopped".into());
                false
            }
        }
    }

    pub(crate) fn apply_reading_scope_hydration(
        &mut self,
        request_id: u64,
        scope: ReadingScope,
        result: Result<Vec<(String, ReadingStatus)>, String>,
    ) -> bool {
        if self.reading_scope != scope
            || self
                .reading_scope_hydration
                .as_ref()
                .is_none_or(|request| request.request_id != request_id || request.scope != scope)
        {
            return false;
        }
        let request = self.reading_scope_hydration.take().unwrap();
        if request.mutation_sequence != self.next_reading_mutation_id {
            // A write may already have been acknowledged and removed from the
            // pending map while this older snapshot was in transit.
            self.request_reading_scope_hydration(scope);
            return true;
        }
        match result {
            Ok(records) => {
                for (key, status) in records {
                    if self
                        .reading_pending_updates
                        .contains_key(&(scope.clone(), key.clone()))
                    {
                        continue;
                    }
                    if let Some(article) = ArticleKey::new(key) {
                        self.reading_store.set(scope.clone(), article, status);
                    }
                }
            }
            Err(error) => self.reading_persistence_error = Some(error),
        }
        true
    }

    pub(crate) fn set_reading_status(&mut self, article_id: &str, status: ReadingStatus) -> bool {
        let Some(article) = ArticleKey::new(article_id.to_owned()) else {
            return false;
        };
        if self.pending_quit != PendingQuitState::Idle {
            return false;
        }
        let reading_scope = self.reading_scope.clone();
        let mutation_key = (reading_scope.clone(), article_id.to_owned());
        let persistence_configured = self.persistence_path.is_some()
            || self.reading_persistence.is_some()
            || self.reading_hydration_pending;
        if persistence_configured
            && !self.reading_pending_updates.contains_key(&mutation_key)
            && self.reading_pending_updates.len() >= MAX_PENDING_READING_UPDATES
        {
            self.reading_persistence_error =
                Some("reading persistence pending update limit reached".to_owned());
            return false;
        }

        let updated_at_ms = super::current_time_ms();
        let previous_status = self
            .reading_pending_updates
            .get(&mutation_key)
            .map(|update| {
                if update.durably_queued {
                    update.status
                } else {
                    update.previous_status
                }
            })
            .unwrap_or_else(|| self.reading_store.status(&reading_scope, &article));
        let mut pending_update = if persistence_configured {
            let mutation_id = self.next_reading_mutation_id;
            let Some(next_mutation_id) = mutation_id.checked_add(1) else {
                self.reading_persistence_error =
                    Some("reading persistence mutation sequence exhausted".to_owned());
                return false;
            };
            self.next_reading_mutation_id = next_mutation_id;
            Some(PendingReadingUpdate {
                mutation_id,
                status,
                updated_at_ms,
                queued_generation: None,
                durably_queued: false,
                admission_unknown: false,
                previous_status,
            })
        } else {
            None
        };

        if let Some(worker) = &self.reading_persistence
            && worker.generation() == self.persistence_generation
            && !self.reading_persistence_stop_pending
            && matches!(
                self.persistence_state,
                super::PersistenceState::Ready | super::PersistenceState::OutboxOnly
            )
            && let Some(update) = pending_update.as_mut()
        {
            match worker.try_set(
                reading_scope.clone(),
                article_id.to_owned(),
                update.status,
                update.updated_at_ms,
                update.mutation_id,
            ) {
                Ok(()) => update.queued_generation = Some(worker.generation()),
                Err(reading_persistence_worker::SendError::QueueFull) => {
                    self.reading_persistence_error =
                        Some("reading persistence queue is full".to_owned());
                    return false;
                }
                Err(reading_persistence_worker::SendError::WorkerStopped) => {
                    self.reading_persistence_error =
                        Some("reading persistence worker stopped before write".to_owned());
                    self.mark_persistence_unavailable();
                }
            }
        }
        if let Some(update) = pending_update {
            self.reading_pending_updates.insert(mutation_key, update);
            self.reading_persistence_activity = Some("Saving reading state".to_owned());
        }
        self.reading_store.set(reading_scope, article, status);
        true
    }

    pub(crate) fn saved_count(&self) -> usize {
        self.reading_store.saved_count(&self.reading_scope)
    }
}
