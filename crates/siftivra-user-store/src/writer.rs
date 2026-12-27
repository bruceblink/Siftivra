//! Application-owned, single-operation lane for the independent reading store.
//!
//! The host selects and authorizes the profile and scope. SQLite runs exclusively
//! on the worker. Closing stops admission and drains accepted work. Filesystem
//! calls cannot be forcibly interrupted, so a timeout keeps the join handle
//! registered for a later off-UI cleanup.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use siftivra_core::vnext::CanonicalArticleUrl;

use crate::{
    ReadingCommand, ReadingListCursor, ReadingListKind, ReadingListPage, ReadingOutcome,
    ReadingReceipt, ReadingScope, ReadingState, ReadingStore, ReadingStoreError,
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static REGISTRY: LazyLock<Arc<Registry>> = LazyLock::new(|| Arc::new(Registry::default()));

type Notify = Arc<dyn Fn() + Send + Sync>;

#[cfg(test)]
type WorkerHook = Option<Notify>;
#[cfg(not(test))]
type WorkerHook = ();

/// An explicit profile choice. Creation requires a new directory.
#[derive(Clone)]
pub enum ReadingProfile {
    Create(PathBuf),
    Open(PathBuf),
    OpenOrCreate(PathBuf),
    OpenIfExists(PathBuf),
}

/// Process-unique, monotonically allocated worker or operation identity.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct ReadingTaskId(u64);

impl ReadingTaskId {
    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingWriterError {
    Capacity,
    IdExhausted,
    SpawnFailed,
    Starting,
    Busy,
    Closed,
}

impl std::fmt::Display for ReadingWriterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "reading writer: {self:?}")
    }
}

impl std::error::Error for ReadingWriterError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadingWriterResult {
    Loaded(Result<ReadingState, ReadingStoreError>),
    Applied(Result<ReadingOutcome, ReadingStoreError>),
    Receipt(Result<Option<ReadingReceipt>, ReadingStoreError>),
    Listed(Result<ReadingListPage, ReadingStoreError>),
    ProfileOpened(Result<(), ReadingStoreError>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadingWriterEvent {
    Ready,
    ProfileMissing,
    StartupFailed(ReadingStoreError),
    Finished {
        task_id: ReadingTaskId,
        result: ReadingWriterResult,
    },
    Panicked {
        task_id: Option<ReadingTaskId>,
    },
}

/// A joined panic is distinct from a clean join and an unfinished worker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadingWriterReap {
    Reaped,
    TimedOut,
    Panicked,
}

/// Cleanup of a dropped owner also returns its unconsumed terminal event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReadingWriterDeferred {
    pub task_id: ReadingTaskId,
    pub outcome: ReadingWriterReap,
    pub event: Option<ReadingWriterEvent>,
}

enum Command {
    Load(ReadingScope, CanonicalArticleUrl),
    Apply(ReadingCommand),
    Receipt(ReadingCommand),
    List(
        ReadingScope,
        ReadingListKind,
        Option<ReadingListCursor>,
        usize,
    ),
    CreateProfile,
    RetryProfile,
}

struct Work {
    id: ReadingTaskId,
    command: Command,
}

struct Mailbox {
    sender: Option<SyncSender<Work>>,
    starting: bool,
    profile_missing: bool,
    startup_failed: bool,
    outstanding: Option<ReadingTaskId>,
    // A panic after publication must not replace an unconsumed result.
    event: Option<ReadingWriterEvent>,
    panic_event: Option<ReadingWriterEvent>,
}

struct Slot {
    id: ReadingTaskId,
    join: Option<JoinHandle<()>>,
    mailbox: Arc<Mutex<Mailbox>>,
    deferred: bool,
    deadline: Option<Instant>,
}

#[derive(Default)]
struct Registry {
    slot: Mutex<Option<Slot>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn next_id() -> Result<ReadingTaskId, ReadingWriterError> {
    NEXT_ID
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
        .map(ReadingTaskId)
        .map_err(|_| ReadingWriterError::IdExhausted)
}

/// The application owns the worker. Window lifetimes must not cancel its work.
pub struct ReadingWriter {
    id: ReadingTaskId,
    registry: Arc<Registry>,
    mailbox: Arc<Mutex<Mailbox>>,
    reaped: Option<ReadingWriterReap>,
}

impl ReadingWriter {
    /// Starts profile creation or opening off the calling thread. Poll for
    /// Ready or StartupFailed before submitting work. The host supplies a wake
    /// callback that schedules a poll on its own UI thread and returns promptly.
    pub fn spawn(
        profile: ReadingProfile,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Result<Self, ReadingWriterError> {
        #[cfg(test)]
        let hook = None;
        #[cfg(not(test))]
        let hook = ();
        Self::spawn_in(profile, Arc::new(wake), Arc::clone(&REGISTRY), hook)
    }

    fn spawn_in(
        profile: ReadingProfile,
        wake: Notify,
        registry: Arc<Registry>,
        hook: WorkerHook,
    ) -> Result<Self, ReadingWriterError> {
        let mut slot = lock(&registry.slot);
        if slot.is_some() {
            return Err(ReadingWriterError::Capacity);
        }
        let id = next_id()?;
        let (sender, receiver) = mpsc::sync_channel(1);
        let mailbox = Arc::new(Mutex::new(Mailbox {
            sender: Some(sender),
            starting: true,
            profile_missing: false,
            startup_failed: false,
            outstanding: None,
            event: None,
            panic_event: None,
        }));
        let worker_mailbox = Arc::clone(&mailbox);
        let join = thread::Builder::new()
            .name(format!("siftivra-reading-{}", id.get()))
            .spawn(move || {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    run(profile, receiver, &worker_mailbox, &wake, hook)
                }));
                if let Err(panic) = result {
                    let mut mailbox = lock(&worker_mailbox);
                    let task_id = if mailbox.event.is_none() {
                        mailbox.outstanding
                    } else {
                        None
                    };
                    mailbox.sender.take();
                    mailbox.starting = false;
                    mailbox.panic_event = Some(ReadingWriterEvent::Panicked { task_id });
                    drop(mailbox);
                    notify(&wake);
                    resume_unwind(panic);
                }
            })
            .map_err(|_| ReadingWriterError::SpawnFailed)?;
        *slot = Some(Slot {
            id,
            join: Some(join),
            mailbox: Arc::clone(&mailbox),
            deferred: false,
            deadline: None,
        });
        drop(slot);
        Ok(Self {
            id,
            registry,
            mailbox,
            reaped: None,
        })
    }

    /// Identifies the worker lifetime. Each admitted operation has its own ID.
    pub fn task_id(&self) -> ReadingTaskId {
        self.id
    }

    pub fn try_load(
        &self,
        scope: ReadingScope,
        article: CanonicalArticleUrl,
    ) -> Result<ReadingTaskId, ReadingWriterError> {
        self.submit(|| Command::Load(scope, article))
    }

    /// The caller retains the exact command when admission fails.
    pub fn try_apply(&self, command: &ReadingCommand) -> Result<ReadingTaskId, ReadingWriterError> {
        self.submit(|| Command::Apply(command.clone()))
    }

    /// Looks up the receipt for the caller's exact command.
    pub fn try_receipt(
        &self,
        command: &ReadingCommand,
    ) -> Result<ReadingTaskId, ReadingWriterError> {
        self.submit(|| Command::Receipt(command.clone()))
    }

    /// Lists one bounded page of saved, later, or hidden URLs in the supplied scope.
    pub fn try_list(
        &self,
        scope: ReadingScope,
        kind: ReadingListKind,
        cursor: Option<ReadingListCursor>,
        limit: usize,
    ) -> Result<ReadingTaskId, ReadingWriterError> {
        self.submit(|| Command::List(scope, kind, cursor, limit))
    }

    /// Explicitly creates a missing profile after the host receives ProfileMissing.
    pub fn try_create_profile(&self) -> Result<ReadingTaskId, ReadingWriterError> {
        self.submit_profile(Command::CreateProfile, true)
    }

    /// Retries the original profile choice after StartupFailed or a failed retry.
    pub fn try_retry_profile(&self) -> Result<ReadingTaskId, ReadingWriterError> {
        self.submit_profile(Command::RetryProfile, false)
    }

    fn submit_profile(
        &self,
        command: Command,
        missing: bool,
    ) -> Result<ReadingTaskId, ReadingWriterError> {
        let mut mailbox = lock(&self.mailbox);
        let sender = mailbox.sender.as_ref().ok_or(ReadingWriterError::Closed)?;
        let permitted = if missing {
            mailbox.profile_missing
        } else {
            mailbox.startup_failed
        };
        if !permitted || mailbox.event.is_some() || mailbox.panic_event.is_some() {
            return Err(ReadingWriterError::Starting);
        }
        if mailbox.outstanding.is_some() {
            return Err(ReadingWriterError::Busy);
        }
        let id = next_id()?;
        match sender.try_send(Work { id, command }) {
            Ok(()) => {
                mailbox.outstanding = Some(id);
                Ok(id)
            }
            Err(TrySendError::Full(_)) => Err(ReadingWriterError::Busy),
            Err(TrySendError::Disconnected(_)) => {
                mailbox.sender.take();
                Err(ReadingWriterError::Closed)
            }
        }
    }

    fn submit(
        &self,
        command: impl FnOnce() -> Command,
    ) -> Result<ReadingTaskId, ReadingWriterError> {
        let mut mailbox = lock(&self.mailbox);
        if mailbox.sender.is_none() {
            return Err(ReadingWriterError::Closed);
        }
        if mailbox.starting || matches!(mailbox.event, Some(ReadingWriterEvent::Ready)) {
            return Err(ReadingWriterError::Starting);
        }
        if mailbox.outstanding.is_some() {
            return Err(ReadingWriterError::Busy);
        }
        let id = next_id()?;
        let sender = mailbox.sender.as_ref().ok_or(ReadingWriterError::Closed)?;
        match sender.try_send(Work {
            id,
            command: command(),
        }) {
            Ok(()) => {
                mailbox.outstanding = Some(id);
                Ok(id)
            }
            Err(TrySendError::Full(_)) => Err(ReadingWriterError::Busy),
            Err(TrySendError::Disconnected(_)) => {
                mailbox.sender.take();
                Err(ReadingWriterError::Closed)
            }
        }
    }

    /// Takes at most one event. An accepted operation remains busy until its
    /// result is taken, so later work cannot overwrite its terminal result.
    pub fn try_event(&self) -> Option<ReadingWriterEvent> {
        take_event(&self.mailbox)
    }

    /// Stops admission atomically. Already accepted work drains to its
    /// transaction boundary, even when the originating window has closed.
    pub fn close(&self) {
        close(&self.mailbox);
    }

    /// Call off the UI thread. Repeated calls can shorten the original deadline
    /// and cannot extend it. A timeout retains the worker and its result.
    pub fn reap_until(&mut self, deadline: Instant) -> ReadingWriterReap {
        self.close();
        if let Some(outcome) = self.reaped {
            return outcome;
        }
        let outcome = reap(&self.registry, self.id, false, deadline);
        if outcome != ReadingWriterReap::TimedOut {
            self.reaped = Some(outcome);
        }
        outcome
    }
}

impl Drop for ReadingWriter {
    fn drop(&mut self) {
        self.close();
        let mut slot = lock(&self.registry.slot);
        if let Some(slot) = slot.as_mut().filter(|slot| slot.id == self.id) {
            slot.deferred = true;
        }
    }
}

fn close(mailbox: &Mutex<Mailbox>) {
    lock(mailbox).sender.take();
}

fn take_event(mailbox: &Mutex<Mailbox>) -> Option<ReadingWriterEvent> {
    let mut mailbox = lock(mailbox);
    let event = mailbox.event.take().or_else(|| mailbox.panic_event.take());
    if matches!(event, Some(ReadingWriterEvent::Finished { .. })) {
        mailbox.outstanding = None;
    }
    event
}

fn notify(wake: &Notify) {
    if catch_unwind(AssertUnwindSafe(|| wake())).is_err() {
        eprintln!("reading writer wake callback failed");
    }
}

fn publish(mailbox: &Mutex<Mailbox>, wake: &Notify, event: ReadingWriterEvent) {
    lock(mailbox).event = Some(event);
    notify(wake);
}

fn run(
    profile: ReadingProfile,
    receiver: Receiver<Work>,
    mailbox: &Mutex<Mailbox>,
    wake: &Notify,
    _hook: WorkerHook,
) {
    let mut store = match open_profile(&profile) {
        Ok(store) => {
            {
                let mut state = lock(mailbox);
                state.starting = false;
                state.event = Some(ReadingWriterEvent::Ready);
            }
            notify(wake);
            store
        }
        Err(error) => {
            let missing = error == ReadingStoreError::NotFound
                && matches!(profile, ReadingProfile::OpenIfExists(_));
            {
                let mut state = lock(mailbox);
                state.profile_missing = missing;
                state.startup_failed = !missing;
                state.event = Some(if missing {
                    ReadingWriterEvent::ProfileMissing
                } else {
                    ReadingWriterEvent::StartupFailed(error)
                });
            }
            notify(wake);
            let Some(store) = recover_profile(&profile, &receiver, mailbox, wake) else {
                return;
            };
            store
        }
    };
    for work in receiver {
        #[cfg(test)]
        if let Some(hook) = &_hook {
            hook();
        }
        let result = match work.command {
            Command::Load(scope, article) => {
                ReadingWriterResult::Loaded(store.load(&scope, &article))
            }
            Command::Apply(command) => ReadingWriterResult::Applied(store.apply(&command)),
            Command::Receipt(command) => ReadingWriterResult::Receipt(store.receipt(&command)),
            Command::List(scope, kind, cursor, limit) => {
                ReadingWriterResult::Listed(store.list(&scope, kind, cursor.as_ref(), limit))
            }
            Command::CreateProfile | Command::RetryProfile => {
                ReadingWriterResult::ProfileOpened(Err(ReadingStoreError::InvalidCommand))
            }
        };
        publish(
            mailbox,
            wake,
            ReadingWriterEvent::Finished {
                task_id: work.id,
                result,
            },
        );
    }
}

fn open_profile(profile: &ReadingProfile) -> Result<ReadingStore, ReadingStoreError> {
    match profile {
        ReadingProfile::Create(path) => ReadingStore::create(path),
        ReadingProfile::Open(path) => ReadingStore::open(path),
        ReadingProfile::OpenIfExists(path) => ReadingStore::open_if_exists(path),
        ReadingProfile::OpenOrCreate(path) => ReadingStore::open_or_create(path),
    }
}

fn recover_profile(
    profile: &ReadingProfile,
    receiver: &Receiver<Work>,
    mailbox: &Mutex<Mailbox>,
    wake: &Notify,
) -> Option<ReadingStore> {
    for work in receiver {
        let opened = match (&work.command, profile) {
            (Command::CreateProfile, ReadingProfile::OpenIfExists(path)) => {
                ReadingStore::open_or_create(path)
            }
            (Command::RetryProfile, _) => open_profile(profile),
            _ => Err(ReadingStoreError::InvalidCommand),
        };
        let result = opened.as_ref().map(|_| ()).map_err(|error| *error);
        {
            let mut state = lock(mailbox);
            state.starting = opened.is_err();
            state.profile_missing = matches!(result, Err(ReadingStoreError::NotFound))
                && matches!(profile, ReadingProfile::OpenIfExists(_));
            state.startup_failed = opened.is_err() && !state.profile_missing;
        }
        publish(
            mailbox,
            wake,
            ReadingWriterEvent::Finished {
                task_id: work.id,
                result: ReadingWriterResult::ProfileOpened(result),
            },
        );
        if let Ok(store) = opened {
            return Some(store);
        }
    }
    None
}

/// Reaps an owner dropped before joining. Call off the UI thread. On timeout
/// the registry retains ownership, and a subsequent call can finish cleanup.
pub fn reap_deferred_reading_writer(deadline: Instant) -> Option<ReadingWriterDeferred> {
    reap_deferred_in(&REGISTRY, deadline)
}

fn reap_deferred_in(registry: &Registry, deadline: Instant) -> Option<ReadingWriterDeferred> {
    let (id, mailbox) = {
        let slot = lock(&registry.slot);
        let slot = slot.as_ref().filter(|slot| slot.deferred)?;
        (slot.id, Arc::clone(&slot.mailbox))
    };
    let outcome = reap(registry, id, true, deadline);
    let event = if outcome == ReadingWriterReap::TimedOut {
        None
    } else {
        take_event(&mailbox)
    };
    Some(ReadingWriterDeferred {
        task_id: id,
        outcome,
        event,
    })
}

fn reap(
    registry: &Registry,
    id: ReadingTaskId,
    deferred: bool,
    deadline: Instant,
) -> ReadingWriterReap {
    loop {
        let (join, remaining) = {
            let mut slot = lock(&registry.slot);
            let Some(slot) = slot
                .as_mut()
                .filter(|slot| slot.id == id && slot.deferred == deferred)
            else {
                return ReadingWriterReap::TimedOut;
            };
            let deadline = slot.deadline.map_or(deadline, |first| first.min(deadline));
            slot.deadline = Some(deadline);
            let remaining = deadline.saturating_duration_since(Instant::now());
            if slot.join.as_ref().is_some_and(JoinHandle::is_finished) {
                (slot.join.take(), remaining)
            } else {
                if remaining.is_zero() {
                    return ReadingWriterReap::TimedOut;
                }
                (None, remaining)
            }
        };
        if let Some(join) = join {
            let outcome = if join.join().is_ok() {
                ReadingWriterReap::Reaped
            } else {
                ReadingWriterReap::Panicked
            };
            let mut slot = lock(&registry.slot);
            if slot.as_ref().is_some_and(|slot| slot.id == id) {
                *slot = None;
            }
            return outcome;
        }
        thread::sleep(remaining.min(Duration::from_millis(1)));
    }
}

#[cfg(test)]
mod tests;
