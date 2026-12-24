use std::path::Path;
use std::sync::mpsc::SyncSender;

use siftivra_storage::{ReadingOutboxOperation, StorageError};

use crate::reading_persistence::{
    ReadingAdmission, ReadingPersistence, ReadingWriteState, outbox_pending_item,
};

use super::{Event, Notify, format_storage_error, send_event};

pub(super) struct UnknownOperation {
    pub(super) mutation_id: u64,
    pub(super) operation: ReadingOutboxOperation,
    pub(super) admission_unknown: bool,
}

pub(super) fn retry_unknown_operations(
    unknown_operations: &mut Vec<UnknownOperation>,
    persistence: &mut ReadingPersistence,
    sender: &SyncSender<Event>,
    notify: &Notify,
    path: &Path,
) -> bool {
    let was_ready = persistence.main_store_ready();
    if !persistence.main_store_ready() {
        match persistence.retry_main_store(path) {
            Ok(_) => {}
            Err(error) => {
                return send_event(sender, notify, Event::Error(format_storage_error(error)));
            }
        }
    }
    let unresolved = std::mem::take(unknown_operations);
    for unknown in unresolved {
        if unknown.admission_unknown {
            if !retry_unknown_admission(unknown, unknown_operations, persistence, sender, notify) {
                return false;
            }
        } else if !retry_unknown_apply(unknown, unknown_operations, persistence, sender, notify) {
            return false;
        }
    }
    if !was_ready && persistence.main_store_ready() {
        match replay_after_main_store_attach(unknown_operations, persistence, sender, notify) {
            Ok(connected) => connected,
            Err(error) => send_event(sender, notify, Event::Error(format_storage_error(error))),
        }
    } else {
        true
    }
}

pub(super) fn replay_after_main_store_attach(
    unknown_operations: &mut Vec<UnknownOperation>,
    persistence: &mut ReadingPersistence,
    sender: &SyncSender<Event>,
    notify: &Notify,
) -> Result<bool, StorageError> {
    let results = persistence.replay_pending_operations()?;
    let mut unknown_results = Vec::new();
    for (operation, result) in results {
        let pending = outbox_pending_item(&operation);
        match result.state {
            ReadingWriteState::Applied => {
                let mutation_id = unknown_operations
                    .iter()
                    .position(|item| item.operation.operation_id == operation.operation_id)
                    .map(|index| unknown_operations.remove(index).mutation_id)
                    .unwrap_or(0);
                if !send_applied(mutation_id, &operation, sender, notify) {
                    return Ok(false);
                }
            }
            ReadingWriteState::Pending => {}
            ReadingWriteState::Unknown(error) => {
                if !unknown_operations
                    .iter()
                    .any(|item| item.operation.operation_id == operation.operation_id)
                {
                    unknown_operations.push(UnknownOperation {
                        mutation_id: 0,
                        operation,
                        admission_unknown: false,
                    });
                }
                unknown_results.push((pending, error));
            }
        }
    }
    if persistence.main_store_ready() {
        let hydration = persistence.hydrate_attached_profile()?;
        if !send_event(sender, notify, Event::Hydrated(hydration.records)) {
            return Ok(false);
        }
    }
    let ready_event = if persistence.main_store_ready() {
        Event::Ready
    } else {
        Event::OutboxOnly {
            error: persistence.main_store_error().map(str::to_owned),
        }
    };
    if !send_event(sender, notify, ready_event) {
        return Ok(false);
    }
    for (pending, error) in unknown_results {
        if !send_event(sender, notify, Event::RecoveryUnknown { pending, error }) {
            return Ok(false);
        }
    }
    Ok(true)
}

fn retry_unknown_admission(
    unknown: UnknownOperation,
    unknown_operations: &mut Vec<UnknownOperation>,
    persistence: &mut ReadingPersistence,
    sender: &SyncSender<Event>,
    notify: &Notify,
) -> bool {
    match persistence.retry_unknown_admission(&unknown.operation) {
        ReadingAdmission::DurablyQueued(operation) => dispatch_retried_admission(
            unknown.mutation_id,
            operation,
            unknown_operations,
            persistence,
            sender,
            notify,
        ),
        ReadingAdmission::AlreadyAcknowledged(operation) => {
            send_applied(unknown.mutation_id, &operation, sender, notify)
        }
        ReadingAdmission::Unknown(operation, error) => {
            let operation_id = operation.operation_id.to_string();
            unknown_operations.push(UnknownOperation {
                mutation_id: unknown.mutation_id,
                operation,
                admission_unknown: true,
            });
            send_event(
                sender,
                notify,
                Event::WriteUnknown {
                    mutation_id: unknown.mutation_id,
                    operation_id,
                    error,
                },
            )
        }
    }
}

fn retry_unknown_apply(
    unknown: UnknownOperation,
    unknown_operations: &mut Vec<UnknownOperation>,
    persistence: &mut ReadingPersistence,
    sender: &SyncSender<Event>,
    notify: &Notify,
) -> bool {
    dispatch_retried_admission(
        unknown.mutation_id,
        unknown.operation,
        unknown_operations,
        persistence,
        sender,
        notify,
    )
}

fn dispatch_retried_admission(
    mutation_id: u64,
    operation: ReadingOutboxOperation,
    unknown_operations: &mut Vec<UnknownOperation>,
    persistence: &mut ReadingPersistence,
    sender: &SyncSender<Event>,
    notify: &Notify,
) -> bool {
    let pending = outbox_pending_item(&operation);
    let operation_id = pending.operation_id.clone();
    if !send_event(
        sender,
        notify,
        Event::WriteQueued {
            mutation_id,
            pending,
        },
    ) {
        return false;
    }
    match persistence.apply_admitted(operation.clone()) {
        Ok(result) => match result.state {
            ReadingWriteState::Applied => send_applied(mutation_id, &operation, sender, notify),
            ReadingWriteState::Pending => send_event(
                sender,
                notify,
                Event::OutboxOnly {
                    error: persistence.main_store_error().map(str::to_owned),
                },
            ),
            ReadingWriteState::Unknown(error) => {
                unknown_operations.push(UnknownOperation {
                    mutation_id,
                    operation,
                    admission_unknown: false,
                });
                send_event(
                    sender,
                    notify,
                    Event::WriteUnknown {
                        mutation_id,
                        operation_id,
                        error,
                    },
                )
            }
        },
        Err(error) => {
            let error = format_storage_error(error);
            unknown_operations.push(UnknownOperation {
                mutation_id,
                operation,
                admission_unknown: false,
            });
            send_event(
                sender,
                notify,
                Event::WriteUnknown {
                    mutation_id,
                    operation_id,
                    error,
                },
            )
        }
    }
}

fn send_applied(
    mutation_id: u64,
    operation: &ReadingOutboxOperation,
    sender: &SyncSender<Event>,
    notify: &Notify,
) -> bool {
    let event = if mutation_id == 0 {
        Event::PendingApplied {
            pending: outbox_pending_item(operation),
        }
    } else {
        Event::WriteApplied {
            mutation_id,
            operation_id: operation.operation_id.to_string(),
        }
    };
    send_event(sender, notify, event)
}
