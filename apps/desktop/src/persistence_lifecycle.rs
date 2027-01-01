//! Owns persistence thread handles until a non-UI coordinator joins them.
//!
//! A slot is reserved before starting each worker. A timed-out worker keeps its
//! slot and join owner until it actually exits. UI polling never joins a thread.

#[cfg(not(test))]
use std::sync::LazyLock;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const MAX_WORKERS: usize = 8;
pub(crate) const MAX_REMOTE_WORKERS: usize = 2;
const RUNNING: u8 = 0;
const JOINING: u8 = 1;
const REAPED: u8 = 2;
const PANICKED: u8 = 3;

static NEXT_TASK: AtomicU64 = AtomicU64::new(1);
type Slots = Mutex<[Option<Slot>; MAX_WORKERS]>;

#[cfg(not(test))]
static SLOTS: LazyLock<Arc<Slots>> =
    LazyLock::new(|| Arc::new(Mutex::new([const { None }; MAX_WORKERS])));

// Each test thread owns its capacity. Join coordinators retain that same owner.
#[cfg(test)]
thread_local! {
    static SLOTS: Arc<Slots> = Arc::new(Mutex::new([const { None }; MAX_WORKERS]));
}

struct Slot {
    id: u64,
    join: Option<JoinHandle<()>>,
}

pub(crate) struct WorkerJoin {
    slots: Arc<Slots>,
    slot: usize,
    id: u64,
    state: Arc<AtomicU8>,
    notify: Arc<dyn Fn() + Send + Sync>,
    kind: &'static str,
}

#[derive(Clone)]
pub(crate) struct JoinWatch {
    id: u64,
    state: Arc<AtomicU8>,
    kind: &'static str,
}

/// Remote reads reserve their own slots so they cannot exhaust persistence capacity.
pub(crate) struct RemoteWorkerSlots(Arc<Slots>);

impl Default for RemoteWorkerSlots {
    fn default() -> Self {
        Self(Arc::new(Mutex::new([const { None }; MAX_WORKERS])))
    }
}

fn slot_owner() -> Arc<Slots> {
    #[cfg(test)]
    return SLOTS.with(Arc::clone);
    #[cfg(not(test))]
    Arc::clone(&SLOTS)
}

fn lock_slots(slots: &Slots) -> MutexGuard<'_, [Option<Slot>; MAX_WORKERS]> {
    slots.lock().unwrap_or_else(PoisonError::into_inner)
}

impl WorkerJoin {
    pub(crate) fn spawn(
        name: &str,
        notify: Arc<dyn Fn() + Send + Sync>,
        run: impl FnOnce() + Send + 'static,
    ) -> Result<Self, String> {
        Self::spawn_in(slot_owner(), MAX_WORKERS, "persistence", name, notify, run)
    }

    pub(crate) fn spawn_remote(
        slots: &RemoteWorkerSlots,
        notify: Arc<dyn Fn() + Send + Sync>,
        run: impl FnOnce() + Send + 'static,
    ) -> Result<Self, String> {
        Self::spawn_in(
            Arc::clone(&slots.0),
            MAX_REMOTE_WORKERS,
            "remote read",
            "remote-read",
            notify,
            run,
        )
    }

    fn spawn_in(
        owner: Arc<Slots>,
        capacity: usize,
        kind: &'static str,
        name: &str,
        notify: Arc<dyn Fn() + Send + Sync>,
        run: impl FnOnce() + Send + 'static,
    ) -> Result<Self, String> {
        let id = NEXT_TASK
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| format!("{kind} task ID exhausted"))?;
        let mut slots = lock_slots(&owner);
        let slot = slots
            .iter()
            .take(capacity)
            .position(Option::is_none)
            .ok_or_else(|| format!("{kind} supervisor capacity is full"))?;
        let join = thread::Builder::new()
            .name(format!("siftivra-{name}-{id}"))
            .spawn(run)
            .map_err(|error| format!("cannot start {name} worker: {error}"))?;
        slots[slot] = Some(Slot {
            id,
            join: Some(join),
        });
        drop(slots);
        Ok(Self {
            slots: owner,
            slot,
            id,
            state: Arc::new(AtomicU8::new(RUNNING)),
            notify,
            kind,
        })
    }

    /// Starts a non-UI join when the worker has exited or shutdown requests it.
    fn start_join(&self) -> bool {
        let mut slots = lock_slots(&self.slots);
        let Some(slot) = slots[self.slot].as_mut().filter(|slot| slot.id == self.id) else {
            return true;
        };
        let Some(join) = slot.join.take() else {
            return true;
        };
        self.state.store(JOINING, Ordering::Release);
        let work = Arc::new(Mutex::new(Some(join)));
        let worker_work = Arc::clone(&work);
        let state = Arc::clone(&self.state);
        let notify = Arc::clone(&self.notify);
        let index = self.slot;
        let id = self.id;
        let kind = self.kind;
        let owner = Arc::clone(&self.slots);
        let started = thread::Builder::new()
            .name(format!("siftivra-reap-{id}"))
            .spawn(move || {
                let join = worker_work
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .take()
                    .expect("worker join owner");
                let result = if join.join().is_ok() {
                    REAPED
                } else {
                    PANICKED
                };
                eprintln!("{kind} worker joined task_id={id} result={result}");
                let mut slots = lock_slots(&owner);
                if slots[index].as_ref().is_some_and(|slot| slot.id == id) {
                    slots[index] = None;
                }
                state.store(result, Ordering::Release);
                drop(slots);
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| notify()));
            });
        if started.is_err() {
            slot.join = work.lock().unwrap_or_else(PoisonError::into_inner).take();
            self.state.store(RUNNING, Ordering::Release);
            eprintln!("{kind} worker join coordinator could not start task_id={id}");
            return false;
        }
        true
    }

    /// Transfers the handle to a non-UI join coordinator without waiting.
    pub(crate) fn begin_join(&self) -> bool {
        self.start_join()
    }

    pub(crate) fn reap_after_terminal(&self) -> bool {
        self.start_join();
        self.state.load(Ordering::Acquire) >= REAPED
    }

    pub(crate) fn watch(&self) -> JoinWatch {
        JoinWatch {
            id: self.id,
            state: Arc::clone(&self.state),
            kind: self.kind,
        }
    }
}

impl Drop for WorkerJoin {
    fn drop(&mut self) {
        self.start_join();
    }
}

/// Waits off the UI thread until a single shared deadline. The join coordinator
/// retains ownership on timeout, so timeout is never reported as a join.
pub(crate) fn wait_for_joins(watches: &[JoinWatch], deadline: Instant) -> bool {
    loop {
        if watches
            .iter()
            .all(|watch| watch.state.load(Ordering::Acquire) >= REAPED)
        {
            return watches
                .iter()
                .all(|watch| watch.state.load(Ordering::Acquire) == REAPED);
        }
        if Instant::now() >= deadline {
            for watch in watches
                .iter()
                .filter(|watch| watch.state.load(Ordering::Acquire) < REAPED)
            {
                eprintln!(
                    "{} worker unreaped task_id={} reason=quit deadline",
                    watch.kind, watch.id
                );
            }
            return false;
        }
        thread::sleep(Duration::from_millis(2));
    }
}

impl crate::state::State {
    /// Stops admission and transfers both worker handles to their join owners.
    pub(crate) fn take_persistence_join_watches(&mut self) -> Vec<JoinWatch> {
        let mut watches = Vec::new();
        if let Some(worker) = self.briefing.worker.take() {
            watches.push(worker.shutdown_watch());
        }
        if let Some(worker) = self.reading_persistence.take()
            && let Some(watch) = worker.shutdown_watch()
        {
            watches.push(watch);
        }
        if let Some(worker) = self.history_persistence.take()
            && let Some(watch) = worker.shutdown_watch()
        {
            watches.push(watch);
        }
        watches
    }
}
