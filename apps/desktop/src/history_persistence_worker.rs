//! Bounded background persistence for explicitly opted-in history snapshots.
//!
//! The worker owns SQLite I/O. Commands are bounded and all results are
//! delivered through a pollable event channel so Rune state never blocks on
//! storage or payload parsing.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use siftivra_api::ArticleSearchRequest;
use siftivra_core::refresh::Ticket;

use crate::feed::{HistorySearchResult, history_result_from_payload};
use crate::history_persistence::{HistoryPersistence, HistoryPersistenceError};

const COMMAND_CAPACITY: usize = 32;

pub(crate) type Notify = Arc<dyn Fn() + Send + Sync + 'static>;

enum Command {
    Hydrate {
        ticket: Ticket,
        base_url: String,
        request: ArticleSearchRequest,
    },
    Save {
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        payload: Vec<u8>,
    },
    Stop,
}

pub(crate) enum Event {
    Hydrated {
        ticket: Ticket,
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        result: Result<Box<HistorySearchResult>, String>,
    },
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
    pub(crate) fn try_hydrate(
        &self,
        ticket: Ticket,
        base_url: String,
        request: ArticleSearchRequest,
    ) -> Result<(), SendError> {
        let _command_gate = self
            .command_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if self.stop_requested.load(Ordering::Acquire) {
            return Err(SendError::WorkerStopped);
        }
        self.sender
            .try_send(Command::Hydrate {
                ticket,
                base_url,
                request,
            })
            .map_err(map_send_error)
    }

    pub(crate) fn try_save(
        &self,
        base_url: String,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        payload: Vec<u8>,
    ) -> Result<(), SendError> {
        let _command_gate = self
            .command_gate
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if self.stop_requested.load(Ordering::Acquire) {
            return Err(SendError::WorkerStopped);
        }
        self.sender
            .try_send(Command::Save {
                base_url,
                request,
                fetched_at_ms,
                payload,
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

pub(crate) fn spawn(path: PathBuf, notify: Notify, generation: u64) -> Handle {
    let (command_sender, command_receiver) = mpsc::sync_channel(COMMAND_CAPACITY);
    let (event_sender, event_receiver) = mpsc::channel();
    let terminated = Arc::new(AtomicBool::new(false));
    let worker_terminated = Arc::clone(&terminated);
    thread::spawn(move || {
        run_worker(
            path,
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
    command_receiver: mpsc::Receiver<Command>,
    event_sender: mpsc::Sender<Event>,
    notify: Notify,
    terminated: Arc<AtomicBool>,
) {
    let mut persistence = match HistoryPersistence::open(path) {
        Ok(persistence) => persistence,
        Err(error) => {
            drop(command_receiver);
            send_terminal_event(
                &event_sender,
                &notify,
                &terminated,
                Event::Error(format_error(error)),
            );
            return;
        }
    };
    send_event(&event_sender, &notify, Event::Ready);

    while let Ok(command) = command_receiver.recv() {
        match command {
            Command::Hydrate {
                ticket,
                base_url,
                request,
            } => match persistence.hydrate_with_timestamp(&base_url, &request) {
                Ok(Some((fetched_at_ms, payload))) => {
                    let result = history_result_from_payload(&request, &payload).map(Box::new);
                    send_event(
                        &event_sender,
                        &notify,
                        Event::Hydrated {
                            ticket,
                            base_url,
                            request,
                            fetched_at_ms,
                            result,
                        },
                    )
                }
                Ok(None) => {}
                Err(error) => send_event(&event_sender, &notify, Event::Error(format_error(error))),
            },
            Command::Save {
                base_url,
                request,
                fetched_at_ms,
                payload,
            } => match persistence.save(&base_url, &request, fetched_at_ms, &payload) {
                Ok(_) => send_event(&event_sender, &notify, Event::WriteApplied),
                Err(error) => send_event(&event_sender, &notify, Event::Error(format_error(error))),
            },
            Command::Stop => {
                drop(persistence);
                drop(command_receiver);
                send_terminal_event(&event_sender, &notify, &terminated, Event::Stopped);
                return;
            }
        }
    }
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

fn send_terminal_event(
    sender: &mpsc::Sender<Event>,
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

fn format_error(error: HistoryPersistenceError) -> String {
    format!("history persistence error: {error}")
}
