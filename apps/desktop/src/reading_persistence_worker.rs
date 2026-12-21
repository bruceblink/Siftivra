//! Bounded background persistence for an explicitly selected desktop database.
//!
//! The worker is started only when the caller supplies `SIFTIVRA_STORAGE_PATH`.
//! It owns all SQLite I/O and communicates with Rune state through a bounded
//! command channel and a pollable event channel.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::Arc;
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
}

pub(crate) enum Event {
    Hydrated(Vec<(String, ReadingStatus)>),
    Ready,
    WriteApplied,
    Error(String),
}

pub(crate) struct Handle {
    sender: SyncSender<Command>,
    receiver: Receiver<Event>,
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
        self.sender
            .try_send(Command::Set {
                article_key,
                status,
                updated_at_ms,
            })
            .map_err(|error| match error {
                TrySendError::Full(_) => SendError::QueueFull,
                TrySendError::Disconnected(_) => SendError::WorkerStopped,
            })
    }

    pub(crate) fn try_event(&self) -> Option<Event> {
        self.receiver.try_recv().ok()
    }
}

pub(crate) fn spawn(
    path: PathBuf,
    scope: StorageScope,
    provider: Arc<dyn StorageKeyProvider>,
    notify: Notify,
) -> Handle {
    let (command_sender, command_receiver) = mpsc::sync_channel(COMMAND_CAPACITY);
    let (event_sender, event_receiver) = mpsc::channel();
    thread::spawn(move || run_worker(path, scope, provider, command_receiver, event_sender, notify));
    Handle {
        sender: command_sender,
        receiver: event_receiver,
    }
}

fn run_worker(
    path: PathBuf,
    scope: StorageScope,
    provider: Arc<dyn StorageKeyProvider>,
    command_receiver: mpsc::Receiver<Command>,
    event_sender: mpsc::Sender<Event>,
    notify: Notify,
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
            return;
        }
    };
    let mut persistence = match ReadingPersistence::open_encrypted(path, scope, &key) {
        Ok(persistence) => persistence,
        Err(error) => {
            send_event(&event_sender, &notify, Event::Error(format_storage_error(error)));
            provider.clear_cached_key();
            return;
        }
    };
    match persistence.hydrate() {
        Ok(records) => send_event(&event_sender, &notify, Event::Hydrated(records)),
        Err(error) => {
            send_event(&event_sender, &notify, Event::Error(format_storage_error(error)));
            provider.clear_cached_key();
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
        }
    }
    provider.clear_cached_key();
}

fn send_event(sender: &mpsc::Sender<Event>, notify: &Notify, event: Event) {
    if sender.send(event).is_ok() {
        notify();
    }
}

fn format_storage_error(error: StorageError) -> String {
    format!("reading persistence error: {error:?}")
}

