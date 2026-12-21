//! Bounded background persistence for an explicitly selected desktop database.
//!
//! The worker is started only when the caller supplies `SIFTIVRA_STORAGE_PATH`.
//! It owns all SQLite I/O and communicates with Rune state through a bounded
//! command channel and a pollable event channel.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use siftivra_core::reading::ReadingStatus;
use siftivra_storage::{StorageError, StorageScope};

use crate::key_provider::StorageKeyProvider;
use crate::reading_persistence::ReadingPersistence;

pub(crate) const STORAGE_PATH_ENV: &str = "SIFTIVRA_STORAGE_PATH";
const COMMAND_CAPACITY: usize = 32;

pub(crate) type Notify = Arc<dyn Fn() + Send + Sync + 'static>;

enum Command {
    Set {
        article_key: String,
        status: ReadingStatus,
        updated_at_ms: i64,
    },
    Stop,
}

pub(crate) enum Event {
    Hydrated(Vec<(String, ReadingStatus)>),
    Ready,
    WriteApplied,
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SendError {
    QueueFull,
    WorkerStopped,
}

impl Handle {
    pub(crate) fn try_set(
        &self,
        article_key: String,
        status: ReadingStatus,
        updated_at_ms: i64,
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
                article_key,
                status,
                updated_at_ms,
            })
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

pub(crate) fn spawn(
    path: PathBuf,
    scope: StorageScope,
    provider: Arc<dyn StorageKeyProvider>,
    notify: Notify,
    generation: u64,
) -> Handle {
    let (command_sender, command_receiver) = mpsc::sync_channel(COMMAND_CAPACITY);
    let (event_sender, event_receiver) = mpsc::channel();
    let terminated = Arc::new(AtomicBool::new(false));
    let worker_terminated = Arc::clone(&terminated);
    thread::spawn(move || {
        run_worker(
            path,
            scope,
            provider,
            command_receiver,
            event_sender,
            notify,
            worker_terminated,
        )
    });
    Handle {
        sender: command_sender,
        receiver: event_receiver,
        command_gate: Mutex::new(()),
        stop_requested: AtomicBool::new(false),
        generation,
        terminated,
    }
}

impl Handle {
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    pub(crate) fn is_terminated(&self) -> bool {
        self.terminated.load(Ordering::Acquire)
    }
}

fn run_worker(
    path: PathBuf,
    scope: StorageScope,
    provider: Arc<dyn StorageKeyProvider>,
    command_receiver: mpsc::Receiver<Command>,
    event_sender: mpsc::Sender<Event>,
    notify: Notify,
    terminated: Arc<AtomicBool>,
) {
    let key = match provider.get_or_create("default", "local") {
        Ok(key) => key,
        Err(error) => {
            send_event(
                &event_sender,
                &notify,
                Event::Error(format!("reading encryption error: {error}")),
            );
            provider.clear_cached_key();
            terminated.store(true, Ordering::Release);
            return;
        }
    };
    let mut persistence = match ReadingPersistence::open_encrypted(path, scope, &key) {
        Ok(persistence) => persistence,
        Err(error) => {
            send_event(&event_sender, &notify, Event::Error(format_storage_error(error)));
            provider.clear_cached_key();
            terminated.store(true, Ordering::Release);
            return;
        }
    };
    match persistence.hydrate() {
        Ok(records) => send_event(&event_sender, &notify, Event::Hydrated(records)),
        Err(error) => {
            send_event(&event_sender, &notify, Event::Error(format_storage_error(error)));
            provider.clear_cached_key();
            terminated.store(true, Ordering::Release);
            return;
        }
    }
    send_event(&event_sender, &notify, Event::Ready);

    while let Ok(command) = command_receiver.recv() {
        match command {
            Command::Set {
                article_key,
                status,
                updated_at_ms,
            } => match persistence.set(&article_key, status, updated_at_ms) {
                Ok(()) => send_event(&event_sender, &notify, Event::WriteApplied),
                Err(error) => send_event(
                    &event_sender,
                    &notify,
                    Event::Error(format_storage_error(error)),
                ),
            },
            Command::Stop => {
                send_event(&event_sender, &notify, Event::Stopped);
                provider.clear_cached_key();
                terminated.store(true, Ordering::Release);
                return;
            }
        }
    }
    provider.clear_cached_key();
    terminated.store(true, Ordering::Release);
}

fn map_send_error(error: TrySendError<Command>) -> SendError {
    match error {
        TrySendError::Full(_) => SendError::QueueFull,
        TrySendError::Disconnected(_) => SendError::WorkerStopped,
    }
}

fn send_event(sender: &mpsc::Sender<Event>, notify: &Notify, event: Event) {
    if sender.send(event).is_ok() {
        notify();
    }
}

fn format_storage_error(error: StorageError) -> String {
    format!("reading persistence error: {error:?}")
}

