//! Bounded background persistence for an explicitly selected desktop database.
//!
//! The worker is started only when the caller supplies `SIFTIVRA_STORAGE_PATH`.
//! It owns all SQLite I/O and communicates with Rune state through a bounded
//! command channel and a pollable event channel.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};

use siftivra_core::reading::{ReadingScope, ReadingStatus};
use siftivra_storage::StorageError;

use crate::persistence_lifecycle::{JoinWatch, WorkerJoin};
use crate::reading_persistence::ReadingOutboxPending;

#[path = "reading_persistence_worker/commands.rs"]
mod commands;
#[path = "reading_persistence_worker/retry.rs"]
mod retry;
#[path = "reading_persistence_worker/startup.rs"]
mod startup;
use retry::{UnknownOperation, replay_after_main_store_attach, retry_unknown_operations};

pub(crate) const STORAGE_PATH_ENV: &str = "SIFTIVRA_STORAGE_PATH";
const COMMAND_CAPACITY: usize = 32;
const EVENT_CAPACITY: usize = 32;
pub(super) const MAX_UNKNOWN_OPERATIONS: usize = crate::state::MAX_PENDING_READING_UPDATES;

pub(crate) type Notify = Arc<dyn Fn() + Send + Sync + 'static>;

enum Command {
    HydrateScope {
        request_id: u64,
        scope: ReadingScope,
    },
    Set {
        mutation_id: u64,
        scope: ReadingScope,
        article_key: String,
        status: ReadingStatus,
        updated_at_ms: i64,
    },
    RetryUnknown,
    Stop,
}

pub(crate) enum Event {
    Hydrated(Vec<(ReadingScope, String, ReadingStatus)>),
    ScopeHydrated {
        request_id: u64,
        scope: ReadingScope,
        result: Result<Vec<(String, ReadingStatus)>, String>,
    },
    HydrationPending {
        pending: Vec<crate::reading_persistence::ReadingOutboxPending>,
        pair_verified: bool,
    },
    Ready,
    OutboxOnly {
        error: Option<String>,
    },
    WriteQueued {
        mutation_id: u64,
        pending: ReadingOutboxPending,
    },
    WriteApplied {
        mutation_id: u64,
        operation_id: String,
    },
    PendingApplied {
        pending: ReadingOutboxPending,
    },
    RecoveryUnknown {
        pending: ReadingOutboxPending,
        error: String,
    },
    WriteUnknown {
        mutation_id: u64,
        operation_id: String,
        error: String,
    },
    WriteFailed {
        mutation_id: u64,
        error: String,
        rejected: bool,
    },
    WriteWorkerFailed {
        mutation_id: u64,
        error: String,
    },
    Stopped,
    Error(String),
}

pub(crate) struct WorkerEvent {
    pub(crate) generation: u64,
    pub(crate) event: Event,
}

pub(crate) struct Handle {
    sender: SyncSender<Command>,
    receiver: Receiver<Event>,
    command_gate: Mutex<()>,
    stop_requested: AtomicBool,
    generation: u64,
    terminated: Arc<AtomicBool>,
    join: Option<WorkerJoin>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SendError {
    QueueFull,
    WorkerStopped,
}

impl Handle {
    pub(crate) fn try_hydrate_scope(
        &self,
        request_id: u64,
        scope: ReadingScope,
    ) -> Result<(), SendError> {
        let _command_gate = self
            .command_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if self.stop_requested.load(Ordering::Acquire) {
            return Err(SendError::WorkerStopped);
        }
        self.sender
            .try_send(Command::HydrateScope { request_id, scope })
            .map_err(map_send_error)
    }

    pub(crate) fn try_set(
        &self,
        scope: ReadingScope,
        article_key: String,
        status: ReadingStatus,
        updated_at_ms: i64,
        mutation_id: u64,
    ) -> Result<(), SendError> {
        let _command_gate = self
            .command_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if self.stop_requested.load(Ordering::Acquire) {
            return Err(SendError::WorkerStopped);
        }
        self.sender
            .try_send(Command::Set {
                mutation_id,
                scope,
                article_key,
                status,
                updated_at_ms,
            })
            .map_err(map_send_error)
    }

    pub(crate) fn try_retry_unknowns(&self) -> Result<(), SendError> {
        let _command_gate = self
            .command_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if self.stop_requested.load(Ordering::Acquire) {
            return Err(SendError::WorkerStopped);
        }
        self.sender
            .try_send(Command::RetryUnknown)
            .map_err(map_send_error)
    }

    /// Queues an ordered stop. A full queue leaves the request retryable.
    pub(crate) fn try_stop(&self) -> Result<(), SendError> {
        let _command_gate = self
            .command_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if self.stop_requested.swap(true, Ordering::AcqRel) {
            return Err(SendError::WorkerStopped);
        }
        match self.sender.try_send(Command::Stop) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.stop_requested.store(false, Ordering::Release);
                Err(SendError::QueueFull)
            }
            Err(TrySendError::Disconnected(_)) => Err(SendError::WorkerStopped),
        }
    }

    pub(crate) fn try_event(&self) -> Option<WorkerEvent> {
        self.receiver.try_recv().ok().map(|event| WorkerEvent {
            generation: self.generation,
            event,
        })
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // Keep dropping the last handle bounded while allowing queued writes to drain.
        let _ = self.try_stop();
    }
}

pub(crate) fn spawn(path: PathBuf, scope: ReadingScope, notify: Notify, generation: u64) -> Handle {
    let (command_sender, command_receiver) = mpsc::sync_channel(COMMAND_CAPACITY);
    let (event_sender, event_receiver) = mpsc::sync_channel(EVENT_CAPACITY);
    let terminated = Arc::new(AtomicBool::new(false));
    let worker_terminated = Arc::clone(&terminated);
    let failure_sender = event_sender.clone();
    let failure_notify = Arc::clone(&notify);
    let failure_terminated = Arc::clone(&terminated);
    let panic_sender = failure_sender.clone();
    let panic_notify = Arc::clone(&failure_notify);
    let join = WorkerJoin::spawn("reading", Arc::clone(&failure_notify), move || {
        let result = catch_unwind(AssertUnwindSafe(|| {
            run_worker(
                path,
                scope,
                command_receiver,
                event_sender,
                notify,
                worker_terminated,
            );
        }));
        if let Err(panic) = result {
            send_terminal_event(
                &panic_sender,
                &panic_notify,
                &failure_terminated,
                Event::Error("reading persistence worker panicked".to_owned()),
            );
            resume_unwind(panic);
        }
    });
    let join = match join {
        Ok(join) => Some(join),
        Err(error) => {
            terminated.store(true, Ordering::Release);
            let _ = failure_sender.try_send(Event::Error(error));
            failure_notify();
            None
        }
    };
    Handle {
        sender: command_sender,
        receiver: event_receiver,
        command_gate: Mutex::new(()),
        stop_requested: AtomicBool::new(false),
        generation,
        terminated,
        join,
    }
}

impl Handle {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn is_terminated(&self) -> bool {
        self.terminated.load(Ordering::Acquire)
            && self
                .join
                .as_ref()
                .is_none_or(WorkerJoin::reap_after_terminal)
    }

    pub(crate) fn shutdown_watch(self) -> Option<JoinWatch> {
        let watch = self.join.as_ref().map(WorkerJoin::watch);
        let _ = self.try_stop();
        drop(self);
        watch
    }

    #[cfg(test)]
    pub(super) fn termination_signal(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.terminated)
    }
}

fn run_worker(
    path: PathBuf,
    scope: ReadingScope,
    command_receiver: mpsc::Receiver<Command>,
    event_sender: SyncSender<Event>,
    notify: Notify,
    terminated: Arc<AtomicBool>,
) {
    let Some((mut persistence, mut unknown)) =
        startup::initialize(&path, &scope, &event_sender, &notify, &terminated)
    else {
        return;
    };
    while let Ok(command) = command_receiver.recv() {
        let outcome = match command {
            Command::HydrateScope { request_id, scope } => {
                let result = persistence
                    .hydrate_for_scope(&scope)
                    .map_err(format_storage_error);
                if send_event(
                    &event_sender,
                    &notify,
                    Event::ScopeHydrated {
                        request_id,
                        scope,
                        result,
                    },
                ) {
                    commands::CommandOutcome::Continue
                } else {
                    commands::CommandOutcome::Disconnected
                }
            }
            Command::Set {
                mutation_id,
                scope,
                article_key,
                status,
                updated_at_ms,
            } => commands::ReadingCommands {
                path: &path,
                persistence: &mut persistence,
                unknown: &mut unknown,
                sender: &event_sender,
                notify: &notify,
            }
            .set(mutation_id, &scope, &article_key, status, updated_at_ms),
            Command::RetryUnknown => {
                if retry_unknown_operations(
                    &mut unknown,
                    &mut persistence,
                    &event_sender,
                    &notify,
                    &path,
                ) {
                    commands::CommandOutcome::Continue
                } else {
                    commands::CommandOutcome::Disconnected
                }
            }
            Command::Stop => commands::CommandOutcome::Fatal(Event::Stopped),
        };
        match outcome {
            commands::CommandOutcome::Continue => {}
            commands::CommandOutcome::Disconnected => break,
            commands::CommandOutcome::Fatal(event) => {
                drop(persistence);
                drop(command_receiver);
                send_terminal_event(&event_sender, &notify, &terminated, event);
                return;
            }
        }
    }
    terminated.store(true, Ordering::Release);
}

pub(super) const fn unknown_recovery_capacity_reached(count: usize) -> bool {
    count >= MAX_UNKNOWN_OPERATIONS
}

fn map_send_error(error: TrySendError<Command>) -> SendError {
    match error {
        TrySendError::Full(_) => SendError::QueueFull,
        TrySendError::Disconnected(_) => SendError::WorkerStopped,
    }
}

fn send_event(sender: &SyncSender<Event>, notify: &Notify, event: Event) -> bool {
    if sender.send(event).is_ok() {
        notify();
        true
    } else {
        false
    }
}

fn send_terminal_event(
    sender: &SyncSender<Event>,
    notify: &Notify,
    terminated: &AtomicBool,
    event: Event,
) {
    let sent = sender.send(event).is_ok();
    terminated.store(true, Ordering::Release);
    if sent {
        notify();
    }
}

fn format_storage_error(error: StorageError) -> String {
    format!("reading persistence error: {error:?}")
}
