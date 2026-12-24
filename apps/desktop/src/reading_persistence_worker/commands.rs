//! Processes one reading command without changing the original operation on retry.

use std::path::Path;
use std::sync::mpsc::SyncSender;

use siftivra_core::reading::{ReadingScope, ReadingStatus};

use crate::reading_persistence::{
    ReadingAdmission, ReadingPersistence, ReadingWriteState, outbox_pending_item,
};

use super::{
    Event, Notify, UnknownOperation, format_storage_error, replay_after_main_store_attach,
    send_event, unknown_recovery_capacity_reached,
};

pub(super) enum CommandOutcome {
    Continue,
    Disconnected,
    Fatal(Event),
}

pub(super) struct ReadingCommands<'a> {
    pub(super) path: &'a Path,
    pub(super) persistence: &'a mut ReadingPersistence,
    pub(super) unknown: &'a mut Vec<UnknownOperation>,
    pub(super) sender: &'a SyncSender<Event>,
    pub(super) notify: &'a Notify,
}

impl ReadingCommands<'_> {
    pub(super) fn set(
        &mut self,
        mutation_id: u64,
        scope: &ReadingScope,
        article_key: &str,
        status: ReadingStatus,
        updated_at_ms: i64,
    ) -> CommandOutcome {
        if unknown_recovery_capacity_reached(self.unknown.len()) {
            return self.publish(Event::WriteFailed {
                mutation_id,
                error: "unknown reading-operation recovery limit reached".to_owned(),
                rejected: false,
            });
        }
        match self.attach_main_store() {
            Ok(true) => {}
            Ok(false) => return CommandOutcome::Disconnected,
            Err(error) => return CommandOutcome::Fatal(Event::Error(format_storage_error(error))),
        }
        match self
            .persistence
            .admit_for_scope(scope, article_key, status, updated_at_ms)
        {
            Ok(ReadingAdmission::DurablyQueued(operation)) => self.apply(mutation_id, operation),
            Ok(ReadingAdmission::AlreadyAcknowledged(operation)) => {
                self.publish(Event::WriteApplied {
                    mutation_id,
                    operation_id: operation.operation_id.to_string(),
                })
            }
            Ok(ReadingAdmission::Unknown(operation, error)) => {
                let operation_id = operation.operation_id.to_string();
                self.unknown.push(UnknownOperation {
                    mutation_id,
                    operation,
                    admission_unknown: true,
                });
                self.publish(Event::WriteUnknown {
                    mutation_id,
                    operation_id,
                    error,
                })
            }
            Err(error) => self.publish(Event::WriteFailed {
                mutation_id,
                rejected: matches!(
                    error,
                    siftivra_storage::StorageError::OutboxCapacity
                        | siftivra_storage::StorageError::OutboxEnvelopeTooLarge
                        | siftivra_storage::StorageError::OutboxPayloadTooLarge
                        | siftivra_storage::StorageError::InvalidScope
                        | siftivra_storage::StorageError::InvalidArticleKey
                        | siftivra_storage::StorageError::InvalidTimestamp
                        | siftivra_storage::StorageError::InvalidReadingStatus
                ),
                error: format_storage_error(error),
            }),
        }
    }

    fn attach_main_store(&mut self) -> Result<bool, siftivra_storage::StorageError> {
        if self.persistence.main_store_ready() {
            return Ok(true);
        }
        if self.persistence.retry_main_store(self.path)? {
            return replay_after_main_store_attach(
                self.unknown,
                self.persistence,
                self.sender,
                self.notify,
            );
        }
        Ok(true)
    }

    fn apply(
        &mut self,
        mutation_id: u64,
        operation: siftivra_storage::ReadingOutboxOperation,
    ) -> CommandOutcome {
        let pending = outbox_pending_item(&operation);
        let operation_id = pending.operation_id.clone();
        if !send_event(
            self.sender,
            self.notify,
            Event::WriteQueued {
                mutation_id,
                pending,
            },
        ) {
            return CommandOutcome::Disconnected;
        }
        match self.persistence.apply_admitted(operation.clone()) {
            Ok(result) => match result.state {
                ReadingWriteState::Applied => self.publish(Event::WriteApplied {
                    mutation_id,
                    operation_id,
                }),
                ReadingWriteState::Pending => self.publish(Event::OutboxOnly {
                    error: self.persistence.main_store_error().map(str::to_owned),
                }),
                ReadingWriteState::Unknown(error) => {
                    self.unknown.push(UnknownOperation {
                        mutation_id,
                        operation,
                        admission_unknown: false,
                    });
                    self.publish(Event::WriteUnknown {
                        mutation_id,
                        operation_id,
                        error,
                    })
                }
            },
            Err(error) => CommandOutcome::Fatal(Event::WriteWorkerFailed {
                mutation_id,
                error: format_storage_error(error),
            }),
        }
    }

    fn publish(&self, event: Event) -> CommandOutcome {
        if send_event(self.sender, self.notify, event) {
            CommandOutcome::Continue
        } else {
            CommandOutcome::Disconnected
        }
    }
}
