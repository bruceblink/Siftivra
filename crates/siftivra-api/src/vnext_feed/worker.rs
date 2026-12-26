//! A bounded, explicitly owned lane for VNext connection and Feed reads.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use siftivra_core::vnext::feed::{FeedProblem, FeedTicket, PreparedFeedRead};

use super::MAX_FEED_WIRE_REQUESTS;
use super::connection::{ConnectionError, FeedConnection};
use super::history_wire::{HistoryFailure, HistoryRead, PreparedHistory};
use crate::{DEFAULT_REQUEST_TIMEOUT, RedirectFreeTransport, RequestId};

mod history;
mod operation;
mod retry;
mod transport;
use transport::Cancellable;

const MAX_WORKERS: usize = 2;
static NEXT_ID: AtomicU64 = AtomicU64::new(1);
type Registry = Arc<Mutex<[Option<WorkerSlot>; MAX_WORKERS]>>;
#[cfg(not(test))]
static OWNERS: LazyLock<Registry> = LazyLock::new(registry);

struct WorkerSlot {
    id: u64,
    join: Option<JoinHandle<()>>,
    deferred: bool,
}

fn registry() -> Registry {
    Arc::new(Mutex::new([const { None }; MAX_WORKERS]))
}

fn owner_registry() -> Registry {
    #[cfg(test)]
    return registry();
    #[cfg(not(test))]
    Arc::clone(&OWNERS)
}

fn owners(registry: &Registry) -> MutexGuard<'_, [Option<WorkerSlot>; MAX_WORKERS]> {
    registry.lock().unwrap_or_else(PoisonError::into_inner)
}

fn next_id() -> Option<u64> {
    // Reserve a disjoint range for all wire requests in a Feed operation.
    // Discovery uses the first two IDs for the node and catalog.
    NEXT_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| {
            id.checked_add(MAX_FEED_WIRE_REQUESTS as u64)
        })
        .ok()
}

/// Admission failures leave the previously accepted request unchanged.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadError {
    Capacity,
    IdExhausted,
    TimeoutOverflow,
    SpawnFailed,
    Closed,
    Busy,
    WorkerStopped,
    /// The service requested a delay, or the bounded delay table is full.
    RetryAfter(Duration),
}

/// A terminal result belongs to exactly one submitted request.
pub enum ReadOutcome {
    Connected(Result<FeedConnection, ConnectionError>),
    History(Result<HistoryRead, HistoryFailure>),
    Feed {
        ticket: FeedTicket,
        result: Result<PreparedFeedRead, FeedProblem>,
    },
    Panicked,
}

pub struct ReadEvent {
    pub request_id: RequestId,
    pub outcome: ReadOutcome,
}

enum Command {
    Connect {
        id: RequestId,
        endpoint: String,
        account: String,
        profile: String,
    },
    Fetch {
        id: RequestId,
        connection: Box<FeedConnection>,
        ticket: FeedTicket,
    },
    History {
        id: RequestId,
        endpoint: String,
        prepared: Box<PreparedHistory>,
    },
}

struct QueuedCommand {
    command: Command,
    deadline: Instant,
}

impl Command {
    fn id(&self) -> RequestId {
        match self {
            Self::Connect { id, .. } | Self::Fetch { id, .. } | Self::History { id, .. } => *id,
        }
    }

    fn endpoint(&self) -> Option<String> {
        match self {
            Self::Connect { endpoint, .. } => {
                crate::node_discovery::normalize_endpoint(endpoint).ok()
            }
            Self::Fetch { connection, .. } => Some(connection.endpoint().to_owned()),
            Self::History { endpoint, .. } => Some(endpoint.clone()),
        }
    }
}

struct Mailbox {
    commands: Option<SyncSender<QueuedCommand>>,
    timeout: Duration,
    stopped: bool,
    active: Option<RequestId>,
    result: Option<ReadEvent>,
    retry: retry::RetryDelays,
}

fn lock(mailbox: &Mutex<Mailbox>) -> MutexGuard<'_, Mailbox> {
    mailbox.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Window handles share one lane. Closing this lane leaves other owners alone.
#[derive(Clone)]
pub struct ReadClient {
    mailbox: Arc<Mutex<Mailbox>>,
}

impl ReadClient {
    /// Starts explicit node and catalog discovery. No Feed request is implicit.
    pub fn connect(
        &self,
        endpoint: String,
        account: String,
        profile: String,
    ) -> Result<RequestId, ReadError> {
        let normalized = crate::node_discovery::normalize_endpoint(&endpoint).ok();
        self.submit(normalized.as_deref(), |id| Command::Connect {
            id,
            endpoint,
            account,
            profile,
        })
    }

    pub fn fetch(
        &self,
        connection: FeedConnection,
        ticket: FeedTicket,
    ) -> Result<RequestId, ReadError> {
        let endpoint = connection.endpoint().to_owned();
        self.submit(Some(&endpoint), |id| Command::Fetch {
            id,
            connection: Box::new(connection),
            ticket,
        })
    }

    fn submit(
        &self,
        endpoint: Option<&str>,
        make: impl FnOnce(RequestId) -> Command,
    ) -> Result<RequestId, ReadError> {
        let mut state = lock(&self.mailbox);
        let sender = state.commands.as_ref().ok_or(ReadError::Closed)?;
        if state.stopped {
            return Err(ReadError::WorkerStopped);
        }
        if let Some(delay) =
            endpoint.and_then(|endpoint| state.retry.remaining(endpoint, Instant::now()))
        {
            return Err(ReadError::RetryAfter(delay));
        }
        let id = RequestId::new(next_id().ok_or(ReadError::IdExhausted)?);
        let deadline = Instant::now()
            .checked_add(state.timeout)
            .ok_or(ReadError::TimeoutOverflow)?;
        match sender.try_send(QueuedCommand {
            command: make(id),
            deadline,
        }) {
            Ok(()) => {
                state.active = Some(id);
                state.result = None;
                Ok(id)
            }
            Err(TrySendError::Full(_)) => Err(ReadError::Busy),
            Err(TrySendError::Disconnected(_)) => Err(ReadError::WorkerStopped),
        }
    }

    /// Returns the remaining wait for this normalized endpoint. A full delay
    /// table also delays new endpoints until a slot becomes available.
    pub fn retry_after(&self, endpoint: &str) -> Option<Duration> {
        let endpoint = crate::node_discovery::normalize_endpoint(endpoint).ok()?;
        lock(&self.mailbox)
            .retry
            .remaining(&endpoint, Instant::now())
    }

    /// Invalidates an in-flight or already published result without waiting
    /// for a blocking transport to return.
    pub fn cancel(&self) {
        let mut state = lock(&self.mailbox);
        state.active = None;
        state.result = None;
    }

    /// Takes each accepted result at most once.
    pub fn poll(&self) -> Option<ReadEvent> {
        let mut state = lock(&self.mailbox);
        let event = state.result.take()?;
        if state.active == Some(event.request_id) {
            state.active = None;
            Some(event)
        } else {
            None
        }
    }

    /// Stops admission and invalidates all window results.
    pub fn close(&self) {
        let mut state = lock(&self.mailbox);
        state.active = None;
        state.result = None;
        state.commands = None;
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadReap {
    Reaped,
    Panicked,
    TimedOut,
}

/// Application owner. Move cleanup to a non-UI coordinator after closing
/// the client. A timeout leaves the handle owned by this object.
pub struct ReadOwner {
    client: ReadClient,
    registry: Registry,
    slot: Option<(usize, u64)>,
    deadline: Option<Instant>,
    reaped: Option<ReadReap>,
}

impl ReadOwner {
    pub fn spawn<T: RedirectFreeTransport + Send + 'static>(
        transport: T,
        wake: Arc<dyn Fn() + Send + Sync>,
    ) -> Result<Self, ReadError> {
        Self::spawn_in(transport, wake, owner_registry())
    }

    /// Sets the total budget for each admitted operation, including queue
    /// wait, every HTTP request and preparation. Zero expires before dispatch.
    pub fn spawn_with_timeout<T: RedirectFreeTransport + Send + 'static>(
        transport: T,
        wake: Arc<dyn Fn() + Send + Sync>,
        timeout: Duration,
    ) -> Result<Self, ReadError> {
        Self::spawn_in_with_timeout(transport, wake, owner_registry(), timeout)
    }

    fn spawn_in<T: RedirectFreeTransport + Send + 'static>(
        transport: T,
        wake: Arc<dyn Fn() + Send + Sync>,
        registry: Registry,
    ) -> Result<Self, ReadError> {
        Self::spawn_in_with_timeout(transport, wake, registry, DEFAULT_REQUEST_TIMEOUT)
    }

    fn spawn_in_with_timeout<T: RedirectFreeTransport + Send + 'static>(
        transport: T,
        wake: Arc<dyn Fn() + Send + Sync>,
        registry: Registry,
        timeout: Duration,
    ) -> Result<Self, ReadError> {
        if Instant::now().checked_add(timeout).is_none() {
            return Err(ReadError::TimeoutOverflow);
        }
        let id = next_id().ok_or(ReadError::IdExhausted)?;
        let mut slots = owners(&registry);
        let slot = slots
            .iter()
            .position(Option::is_none)
            .ok_or(ReadError::Capacity)?;
        let (commands, receiver) = mpsc::sync_channel(1);
        let mailbox = Arc::new(Mutex::new(Mailbox {
            commands: Some(commands),
            timeout,
            stopped: false,
            active: None,
            result: None,
            retry: retry::RetryDelays::default(),
        }));
        let worker_mailbox = Arc::clone(&mailbox);
        let join = thread::Builder::new()
            .name(format!("siftivra-vnext-read-{id}"))
            .spawn(move || run(transport, receiver, worker_mailbox, wake))
            .map_err(|_| ReadError::SpawnFailed)?;
        slots[slot] = Some(WorkerSlot {
            id,
            join: Some(join),
            deferred: false,
        });
        drop(slots);
        Ok(Self {
            client: ReadClient { mailbox },
            registry,
            slot: Some((slot, id)),
            deadline: None,
            reaped: None,
        })
    }

    pub fn client(&self) -> ReadClient {
        self.client.clone()
    }

    /// Close first, then call from a non-UI thread with a fixed deadline.
    pub fn reap_until(&mut self, deadline: Instant) -> ReadReap {
        self.client.close();
        let deadline = self.deadline.map_or(deadline, |first| first.min(deadline));
        self.deadline = Some(deadline);
        let Some((slot, id)) = self.slot else {
            return self.reaped.expect("worker has a terminal join result");
        };
        loop {
            let join = take_finished(&self.registry, slot, id, false);
            if let Some(join) = join {
                let result = join.join();
                release(&self.registry, slot, id);
                self.slot = None;
                let reaped = if result.is_ok() {
                    ReadReap::Reaped
                } else {
                    ReadReap::Panicked
                };
                self.reaped = Some(reaped);
                return reaped;
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return ReadReap::TimedOut;
            }
            thread::sleep(remaining.min(Duration::from_millis(2)));
        }
    }
}

fn take_finished(
    registry: &Registry,
    slot: usize,
    id: u64,
    deferred: bool,
) -> Option<JoinHandle<()>> {
    let mut slots = owners(registry);
    let entry = slots[slot]
        .as_mut()
        .filter(|entry| entry.id == id && entry.deferred == deferred)?;
    if entry.join.as_ref().is_some_and(JoinHandle::is_finished) {
        entry.join.take()
    } else {
        None
    }
}

fn release(registry: &Registry, slot: usize, id: u64) {
    let mut slots = owners(registry);
    if slots[slot].as_ref().is_some_and(|entry| entry.id == id) {
        slots[slot] = None;
    }
}

impl Drop for ReadOwner {
    fn drop(&mut self) {
        self.client.close();
        let Some((slot, id)) = self.slot.take() else {
            return;
        };
        // Keep the handle in the bounded registry even if starting the
        // coordinator fails. A later off-UI cleanup can reap it.
        {
            let mut slots = owners(&self.registry);
            if let Some(entry) = slots[slot].as_mut().filter(|entry| entry.id == id) {
                entry.deferred = true;
            }
        }
        let registry = Arc::clone(&self.registry);
        let started = thread::Builder::new()
            .name(format!("siftivra-vnext-reap-{id}"))
            .spawn(move || {
                let join = {
                    let mut slots = owners(&registry);
                    slots[slot]
                        .as_mut()
                        .filter(|entry| entry.id == id)
                        .and_then(|entry| entry.join.take())
                };
                if let Some(join) = join {
                    let succeeded = join.join().is_ok();
                    eprintln!("VNext read worker joined task_id={id} succeeded={succeeded}");
                    release(&registry, slot, id);
                }
            });
        if started.is_err() {
            eprintln!("VNext read worker remains owned task_id={id} reason=cleanup-start-failed");
            // A failed coordinator must keep its registry alive.
            retain_failed_registry(&self.registry);
        }
    }
}

/// Reaps finished workers whose cleanup coordinator could not start.
/// Call from a non-UI cleanup path. Unfinished handles remain registered.
fn reap_registry(registry: &Registry) -> usize {
    let candidates: Vec<_> = owners(registry)
        .iter()
        .enumerate()
        .filter_map(|(slot, entry)| {
            entry
                .as_ref()
                .filter(|entry| entry.deferred)
                .map(|entry| (slot, entry.id))
        })
        .collect();
    let mut reaped = 0;
    for (slot, id) in candidates {
        if let Some(join) = take_finished(registry, slot, id, true) {
            let succeeded = join.join().is_ok();
            eprintln!("VNext read worker joined task_id={id} succeeded={succeeded}");
            release(registry, slot, id);
            reaped += 1;
        }
    }
    reaped
}

// Retain ownership if the OS cannot start a cleanup coordinator. The bounded
// registry can be retried from an off-UI application cleanup path.
fn failed_registries() -> &'static Mutex<[Option<Registry>; MAX_WORKERS]> {
    static FAILED: LazyLock<Mutex<[Option<Registry>; MAX_WORKERS]>> =
        LazyLock::new(|| Mutex::new([const { None }; MAX_WORKERS]));
    &FAILED
}

fn retain_failed_registry(registry: &Registry) {
    let mut failed = failed_registries()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    if !failed
        .iter()
        .flatten()
        .any(|entry| Arc::ptr_eq(entry, registry))
        && let Some(slot) = failed.iter_mut().find(|slot| slot.is_none())
    {
        *slot = Some(Arc::clone(registry));
    }
}

/// Retries finished workers retained after a cleanup coordinator failed to start.
/// Call from a non-UI cleanup path.
pub fn reap_deferred() -> usize {
    let mut failed = failed_registries()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let mut count = 0;
    for slot in failed.iter_mut() {
        if let Some(registry) = slot {
            count += reap_registry(registry);
            if owners(registry).iter().all(Option::is_none) {
                *slot = None;
            }
        }
    }
    count
}

fn current(mailbox: &Mutex<Mailbox>, id: RequestId) -> bool {
    lock(mailbox).active == Some(id)
}

fn run<T: RedirectFreeTransport>(
    mut transport: T,
    commands: Receiver<QueuedCommand>,
    mailbox: Arc<Mutex<Mailbox>>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    while let Ok(QueuedCommand { command, deadline }) = commands.recv() {
        let id = command.id();
        if !current(&mailbox, id) {
            continue;
        }
        let endpoint = command.endpoint();
        let mut transport =
            Cancellable::new(&mut transport, &mailbox, id, deadline, endpoint.as_deref());
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            operation::execute(
                &mut transport,
                command,
                &mailbox,
                deadline,
                endpoint.as_deref(),
            )
        }));
        let (outcome, panic) = match outcome {
            Ok(Some(outcome)) => (outcome, None),
            // Cancellation during preparation leaves the next command queued.
            Ok(None) => continue,
            Err(payload) => (ReadOutcome::Panicked, Some(payload)),
        };
        let mut outcome = Some(outcome);
        let mut discarded = None;
        let published = {
            let mut state = lock(&mailbox);
            // Mark the lane stopped before waking the host. If a newer
            // command was accepted while this one ran, that command can no
            // longer execute and must receive the terminal failure instead.
            let result_id = if panic.is_some() {
                state.stopped = true;
                state.active
            } else {
                state.active.filter(|active| *active == id)
            };
            if let Some(request_id) = result_id {
                let result = outcome.take().expect("worker result");
                let result = if panic.is_none() && Instant::now() >= deadline {
                    let (result, old) = operation::expire_success(result);
                    discarded = old;
                    result
                } else {
                    result
                };
                state.result = Some(ReadEvent {
                    request_id,
                    outcome: result,
                });
                true
            } else {
                false
            }
        };
        // Release a late, potentially large prepared result outside the lock.
        drop(discarded);
        drop(outcome);
        if published {
            // Close may race this wake. Poll still checks the active ID under
            // the same lock, so a wake cannot publish a closed result.
            let _ = catch_unwind(AssertUnwindSafe(|| wake()));
        }
        if let Some(payload) = panic {
            std::panic::resume_unwind(payload);
        }
    }
}

#[cfg(test)]
mod tests;
