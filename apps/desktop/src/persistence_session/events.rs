//! Applies worker events on the UI thread after the generation fence.

use super::*;

impl State {
    pub(super) fn apply_reading_persistence_event(
        &mut self,
        event: reading_persistence_worker::Event,
    ) -> bool {
        use reading_persistence_worker::Event;
        match event {
            Event::ScopeHydrated {
                request_id,
                scope,
                result,
            } => self.apply_reading_scope_hydration(request_id, scope, result),
            Event::Hydrated(_)
            | Event::HydrationPending { .. }
            | Event::Ready
            | Event::OutboxOnly { .. }
            | Event::Stopped
            | Event::Error(_) => self.apply_reading_lifecycle_event(event),
            _ => self.apply_reading_write_event(event),
        }
    }

    fn apply_reading_lifecycle_event(&mut self, event: reading_persistence_worker::Event) -> bool {
        match event {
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
            }
            reading_persistence_worker::Event::HydrationPending {
                pending,
                pair_verified,
            } => {
                self.reading_outbox_pending = pending
                    .into_iter()
                    .map(|item| ((item.scope.clone(), item.article_key.clone()), item))
                    .collect();
                self.reading_outbox_pair_verified = pair_verified;
            }
            reading_persistence_worker::Event::Ready => {
                let recovered_from_outbox_only =
                    self.persistence_state == PersistenceState::OutboxOnly;
                if recovered_from_outbox_only {
                    self.persistence_state = PersistenceState::Starting;
                    self.history_persistence_ready = false;
                }
                self.reading_persistence_error = None;
                self.reading_outbox_pair_verified = true;
                self.reading_persistence_activity = if recovered_from_outbox_only {
                    Some("Main store recovered".to_owned())
                } else if self
                    .reading_pending_updates
                    .values()
                    .any(|update| !update.durably_queued)
                {
                    Some("Saving reading state".to_owned())
                } else if !self.reading_outbox_pending.is_empty() {
                    Some("Reading state pending recovery".to_owned())
                } else {
                    None
                };
                self.reading_hydration_pending = false;
                self.mark_reading_persistence_ready();
            }
            reading_persistence_worker::Event::OutboxOnly { error } => {
                self.persistence_state = PersistenceState::OutboxOnly;
                self.reading_outbox_pair_verified = false;
                self.reading_persistence_error = error.clone();
                self.reading_persistence_activity = Some(match error {
                    Some(_) => "Outbox available · main store needs recovery".to_owned(),
                    None => "Outbox available · main store unavailable".to_owned(),
                });
                self.reading_hydration_pending = false;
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
            }
            reading_persistence_worker::Event::Error(error) => {
                self.reading_persistence_error = Some(error);
                self.reading_hydration_pending = false;
                self.mark_persistence_unavailable();
            }
            _ => unreachable!("write event routed to lifecycle handler"),
        }
        true
    }

    fn apply_reading_write_event(&mut self, event: reading_persistence_worker::Event) -> bool {
        match event {
            reading_persistence_worker::Event::WriteQueued {
                mutation_id,
                pending,
            } => {
                self.mark_reading_update_durably_queued(mutation_id);
                if let Some(update) = self
                    .reading_pending_updates
                    .get_mut(&(pending.scope.clone(), pending.article_key.clone()))
                    && update.mutation_id > mutation_id
                {
                    update.previous_status = pending.status;
                }
                self.reading_unknown_operation_ids
                    .remove(&pending.operation_id);
                self.reading_outbox_pending.insert(
                    (pending.scope.clone(), pending.article_key.clone()),
                    pending,
                );
                self.reading_persistence_error = None;
                self.reading_persistence_activity = Some("Reading state durably queued".to_owned());
            }
            reading_persistence_worker::Event::WriteApplied {
                mutation_id,
                operation_id,
            } => {
                self.acknowledge_reading_update(mutation_id);
                self.reading_unknown_operation_ids.remove(&operation_id);
                self.remove_reading_outbox_pending(&operation_id);
                self.reading_persistence_activity = Some("Reading state applied".to_owned());
            }
            reading_persistence_worker::Event::PendingApplied { pending } => {
                self.reading_unknown_operation_ids
                    .remove(&pending.operation_id);
                self.apply_replayed_reading_state(pending);
                self.reading_persistence_activity = Some("Reading state applied".to_owned());
            }
            reading_persistence_worker::Event::RecoveryUnknown { pending, error } => {
                self.reading_unknown_operation_ids
                    .insert(pending.operation_id.clone());
                self.reading_outbox_pending.insert(
                    (pending.scope.clone(), pending.article_key.clone()),
                    pending,
                );
                self.reading_persistence_error = Some(error);
                self.reading_persistence_activity =
                    Some("Reading state pending recovery".to_owned());
            }
            reading_persistence_worker::Event::WriteUnknown {
                mutation_id,
                operation_id,
                error,
            } => {
                if let Some(update) = self
                    .reading_pending_updates
                    .values_mut()
                    .find(|update| update.mutation_id == mutation_id)
                {
                    update.admission_unknown = !update.durably_queued;
                }
                self.reading_unknown_operation_ids.insert(operation_id);
                self.reading_persistence_error = Some(format!("{error} (update {mutation_id})"));
                self.reading_persistence_activity =
                    Some("Reading write result is uncertain".to_owned());
            }
            reading_persistence_worker::Event::WriteFailed {
                mutation_id,
                error,
                rejected,
            } => {
                if rejected {
                    self.rollback_rejected_reading_update(mutation_id);
                } else if let Some(update) = self
                    .reading_pending_updates
                    .values_mut()
                    .find(|update| update.mutation_id == mutation_id)
                {
                    // The worker explicitly rejected admission before a durable commit.
                    update.queued_generation = None;
                }
                self.reading_persistence_error = Some(format!("{error} (update {mutation_id})"));
                self.reading_persistence_activity = Some("Reading state was not saved".to_owned());
                if !rejected {
                    self.mark_persistence_unavailable();
                }
            }
            reading_persistence_worker::Event::WriteWorkerFailed { mutation_id, error } => {
                self.reading_persistence_error = Some(format!("{error} (update {mutation_id})"));
                self.reading_persistence_activity =
                    Some("Durable reading write needs main-store recovery".to_owned());
                self.mark_persistence_unavailable();
            }
            _ => unreachable!("lifecycle event routed to write handler"),
        }
        true
    }
}
