//! Bounded background persistence for explicitly opted-in history snapshots.
//!
//! The worker owns SQLite I/O. Commands are bounded and all results are
//! delivered through a pollable event channel so Rune state never blocks on
//! storage or payload parsing.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;

use siftivra_api::ArticleSearchRequest;

use crate::history_persistence::{HistoryPersistence, HistoryPersistenceError};
use crate::key_provider::StorageKeyProvider;

const COMMAND_CAPACITY: usize = 32;

pub(crate) type Notify = Arc<dyn Fn() + Send + Sync + 'static>;

enum Command {
    Hydrate {
        base_url: String,
        request: ArticleSearchRequest,
    },
    Save {
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        payload: Vec<u8>,
    },
}

pub(crate) enum Event {
    Hydrated {
        base_url: String,
        request: ArticleSearchRequest,
        payload: Vec<u8>,
    },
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
    pub(crate) fn try_hydrate(
        &self,
        base_url: String,
        request: ArticleSearchRequest,
    ) -> Result<(), SendError> {
        self.sender
            .try_send(Command::Hydrate { base_url, request })
            .map_err(map_send_error)
    }

    pub(crate) fn try_save(
        &self,
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        payload: Vec<u8>,
    ) -> Result<(), SendError> {
        self.sender
            .try_send(Command::Save {
                base_url,
                request,
                fetched_at_ms,
                payload,
            })
            .map_err(map_send_error)
    }

    pub(crate) fn try_event(&self) -> Option<Event> {
        self.receiver.try_recv().ok()
    }
}

pub(crate) fn spawn(
    path: PathBuf,
    provider: Arc<dyn StorageKeyProvider>,
    notify: Notify,
) -> Handle {
    let (command_sender, command_receiver) = mpsc::sync_channel(COMMAND_CAPACITY);
    let (event_sender, event_receiver) = mpsc::channel();
    thread::spawn(move || run_worker(path, provider, command_receiver, event_sender, notify));
    Handle {
        sender: command_sender,
        receiver: event_receiver,
    }
}

fn run_worker(
    path: PathBuf,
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
                Event::Error(format!("history encryption error: {error}")),
            );
            provider.clear_cached_key();
            return;
        }
    };
    let mut persistence = match HistoryPersistence::open_encrypted(path, &key) {
        Ok(persistence) => persistence,
        Err(error) => {
            send_event(&event_sender, &notify, Event::Error(format_error(error)));
            provider.clear_cached_key();
            return;
        }
    };
    send_event(&event_sender, &notify, Event::Ready);

    while let Ok(command) = command_receiver.recv() {
        match command {
            Command::Hydrate { base_url, request } => {
                match persistence.hydrate(&base_url, &request) {
                    Ok(Some(payload)) => send_event(
                        &event_sender,
                        &notify,
                        Event::Hydrated {
                            base_url,
                            request,
                            payload,
                        },
                    ),
                    Ok(None) => {}
                    Err(error) => {
                        send_event(&event_sender, &notify, Event::Error(format_error(error)))
                    }
                }
            }
            Command::Save {
                base_url,
                request,
                fetched_at_ms,
                payload,
            } => match persistence.save(&base_url, &request, fetched_at_ms, &payload) {
                Ok(_) => send_event(&event_sender, &notify, Event::WriteApplied),
                Err(error) => {
                    send_event(&event_sender, &notify, Event::Error(format_error(error)))
                }
            },
        }
    }
    provider.clear_cached_key();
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

fn format_error(error: HistoryPersistenceError) -> String {
    format!("history persistence error: {error}")
}

