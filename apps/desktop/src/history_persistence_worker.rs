//! Bounded background persistence for explicitly opted-in history snapshots.
//!
//! The worker owns SQLite I/O. Commands are bounded and all results are
//! delivered through a pollable event channel so Rune state never blocks on
//! storage or payload parsing.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};

use siftivra_api::ArticleSearchRequest;
use siftivra_core::refresh::Ticket;

use crate::feed::{HistorySearchResult, history_result_from_payload};
use crate::history_persistence::{
    HistoryCacheLocation, HistoryPersistence, HistoryPersistenceError,
};
use crate::persistence_lifecycle::{JoinWatch, WorkerJoin};

const COMMAND_CAPACITY: usize = 32;
const EVENT_CAPACITY: usize = 32;

pub(crate) type Notify = Arc<dyn Fn() + Send + Sync + 'static>;

enum Command {
    Hydrate {
        ticket: Ticket,
        location: HistoryCacheLocation,
        request: ArticleSearchRequest,
    },
    Save {
        location: HistoryCacheLocation,
        request: ArticleSearchRequest,
        fetched_at_ms: i64,
        payload: Vec<u8>,
    },
    Stop,
}

pub(crate) enum Event {
    Hydrated {
        ticket: Ticket,
        location: HistoryCacheLocation,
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
    join: Option<WorkerJoin>,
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
        location: impl Into<HistoryCacheLocation>,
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
                location: location.into(),
                request,
            })
            .map_err(map_send_error)
    }

    pub(crate) fn try_save(
        &self,
        location: impl Into<HistoryCacheLocation>,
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
                location: location.into(),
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
    let (event_sender, event_receiver) = mpsc::sync_channel(EVENT_CAPACITY);
    let terminated = Arc::new(AtomicBool::new(false));
    let worker_terminated = Arc::clone(&terminated);
    let failure_sender = event_sender.clone();
    let failure_notify = Arc::clone(&notify);
    let failure_terminated = Arc::clone(&terminated);
    let panic_sender = failure_sender.clone();
    let panic_notify = Arc::clone(&failure_notify);
    let join = WorkerJoin::spawn("history", Arc::clone(&failure_notify), move || {
        let result = catch_unwind(AssertUnwindSafe(|| {
            run_worker(
                path,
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
                Event::Error("history persistence worker panicked".to_owned()),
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
}

fn run_worker(
    path: PathBuf,
    command_receiver: mpsc::Receiver<Command>,
    event_sender: SyncSender<Event>,
    notify: Notify,
    terminated: Arc<AtomicBool>,
) {
    let mut persistence = match open_existing_with_retry(&path) {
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
    let mut reporting = send_event(&event_sender, &notify, Event::Ready);

    while let Ok(command) = command_receiver.recv() {
        let event = match command {
            Command::Hydrate { .. } if !reporting => None,
            Command::Hydrate {
                ticket,
                location,
                request,
            } => match persistence.hydrate_with_timestamp(&location, &request) {
                Ok(Some((fetched_at_ms, payload))) => {
                    let result = history_result_from_payload(&request, &payload).map(Box::new);
                    Some(Event::Hydrated {
                        ticket,
                        location,
                        request,
                        fetched_at_ms,
                        result,
                    })
                }
                Ok(None) => None,
                Err(error) => Some(Event::Error(format_error(error))),
            },
            Command::Save {
                location,
                request,
                fetched_at_ms,
                payload,
            } => match persistence.save(&location, &request, fetched_at_ms, &payload) {
                Ok(_) => Some(Event::WriteApplied),
                Err(error) => Some(Event::Error(format_error(error))),
            },
            Command::Stop => {
                drop(persistence);
                drop(command_receiver);
                send_terminal_event(&event_sender, &notify, &terminated, Event::Stopped);
                return;
            }
        };
        if reporting && let Some(event) = event {
            reporting = send_event(&event_sender, &notify, event);
        }
    }
    terminated.store(true, Ordering::Release);
}

/// Reading recovery can briefly hold the main database write lock while the
/// history worker opens. Retry only that lock failure on the worker thread.
fn open_existing_with_retry(
    path: &std::path::Path,
) -> Result<HistoryPersistence, HistoryPersistenceError> {
    for attempt in 0..=8 {
        match HistoryPersistence::open_existing(path) {
            Err(HistoryPersistenceError::Storage(error))
                if error.is_database_busy() && attempt < 8 =>
            {
                std::thread::sleep(std::time::Duration::from_millis(25))
            }
            result => return result,
        }
    }
    unreachable!("bounded history open attempts return on the final attempt")
}

fn map_send_error(error: TrySendError<Command>) -> SendError {
    match error {
        TrySendError::Full(_) => SendError::QueueFull,
        TrySendError::Disconnected(_) => SendError::WorkerStopped,
    }
}

fn send_event(sender: &SyncSender<Event>, notify: &Notify, event: Event) -> bool {
    if sender.send(event).is_err() {
        eprintln!("history persistence result receiver disconnected; draining accepted commands");
        return false;
    }
    notify();
    true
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

fn format_error(error: HistoryPersistenceError) -> String {
    format!("history persistence error: {error}")
}

#[cfg(test)]
#[path = "history_persistence_worker/lifecycle_tests.rs"]
mod lifecycle_tests;
