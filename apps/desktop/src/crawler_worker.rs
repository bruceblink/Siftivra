//! Bounded worker lane for explicit crawler-runtime requests.
//!
//! The application State owns the worker handle and request controls. The
//! worker performs runtime, parser and Feed-boundary work away from Rune's UI
//! thread. Refresh tickets decide whether a completed result may update State.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rune::{QuitCleanup, Tx, Waker};
use siftivra_core::refresh::Ticket;
use siftivra_crawler_transport::{CrawlerRequestId, CrawlerRuntime};

use crate::crawler_batch::{
    CrawlRequest, CrawlerBatchError, CrawlerEndpointRequest, CrawlerRefreshScope,
    CrawlerRequestSpec, execute_request,
};
use crate::persistence_lifecycle::{JoinWatch, wait_for_joins};
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::State;

#[path = "crawler_worker/cleanup.rs"]
mod cleanup;
#[path = "crawler_worker/refresh_state.rs"]
mod refresh_state;
pub(crate) use cleanup::{on_quit_cleanup, transfer_session_end_worker};

const COMMAND_CAPACITY: usize = 1;
const RESULT_CAPACITY: usize = 1;
const MAX_SUPERVISED_WORKERS: usize = 2;
#[cfg(test)]
const INTERACTIVE_QUIT_BUDGET: Duration = Duration::from_millis(40);
#[cfg(not(test))]
const INTERACTIVE_QUIT_BUDGET: Duration = Duration::from_secs(2);

static NEXT_TASK_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_REQUEST_ID: AtomicU64 = AtomicU64::new(1);

/// Process-owned handle storage for tasks that an OS session end cannot wait
/// for. Keeping the handle here makes the unresolved task explicit and owned.
static PROCESS_SUPERVISOR: Mutex<[SupervisorEntry; MAX_SUPERVISED_WORKERS]> =
    Mutex::new([const { SupervisorEntry::Vacant }; MAX_SUPERVISED_WORKERS]);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TaskId(u64);

struct UnreapedTask {
    task_id: TaskId,
    join: Option<JoinHandle<()>>,
}

enum SupervisorEntry {
    Vacant,
    Active(TaskId),
    Unreaped(UnreapedTask),
    Joined { task_id: TaskId, succeeded: bool },
}

enum Command {
    Run(Box<CrawlRequest>),
    Stop,
}

pub(crate) struct CrawlerWorkerEvent {
    pub(crate) ticket: Ticket,
    pub(crate) request_id: CrawlerRequestId,
    pub(crate) result: Result<RemoteFeedResult, CrawlerBatchError>,
    pub(crate) refresh_state: Option<(Arc<CrawlerRefreshScope>, Vec<CrawlerEndpointRequest>)>,
}

/// A caller-owned control for one request. Cancellation is cooperative. The
/// ticket remains the final guard against a mock or blocking getter returning
/// a late success after the UI has moved on.
pub(crate) struct CrawlerRequestControl {
    ticket: Ticket,
    pub(crate) request_id: CrawlerRequestId,
    cancelled: Arc<AtomicBool>,
    endpoints: Vec<(CrawlerRuntime, CrawlerRequestId)>,
}

impl CrawlerRequestControl {
    fn new(
        ticket: Ticket,
        request_id: CrawlerRequestId,
        spec: &CrawlerRequestSpec,
    ) -> Result<Self, String> {
        let endpoints = spec
            .endpoints
            .iter()
            .map(|endpoint| {
                next_request_id()
                    .map(|id| (endpoint.runtime.clone(), id))
                    .ok_or_else(|| "crawler request ID exhausted".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            ticket,
            request_id,
            cancelled: Arc::new(AtomicBool::new(false)),
            endpoints,
        })
    }

    pub(crate) fn cancel_and_fence(&self) {
        self.cancelled.store(true, Ordering::Release);
        for (runtime, request_id) in &self.endpoints {
            runtime.cancel_request(*request_id);
            runtime.fence_request(*request_id);
        }
    }
}

/// One supervised actor with one waiting command and one waiting result.
pub(crate) struct CrawlerWorker {
    task_id: TaskId,
    commands: SyncSender<Command>,
    results: Option<Receiver<CrawlerWorkerEvent>>,
    terminal: Option<Receiver<WorkerTerminal>>,
    join: Option<JoinHandle<()>>,
    stopping: Arc<AtomicBool>,
    pending_results: Arc<AtomicUsize>,
    supervisor_slot: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WorkerExit {
    Stopped,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WorkerTerminal {
    task_id: TaskId,
    exit: WorkerExit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CleanupReport {
    pub(crate) task_id: TaskId,
    pub(crate) reaped: bool,
    pub(crate) timed_out: bool,
    pub(crate) succeeded: bool,
}

struct CleanupWork {
    crawler: Option<(TaskId, usize, Receiver<WorkerTerminal>, JoinHandle<()>)>,
    persistence: Vec<JoinWatch>,
    deadline: Instant,
    cleanup: QuitCleanup,
    observer: Option<SyncSender<CleanupReport>>,
}

impl CrawlerWorker {
    pub(crate) fn spawn(shared_waker: Arc<Mutex<Option<Waker>>>) -> Result<Self, String> {
        let Some(task_id) = next_task_id() else {
            return Err("crawler task ID exhausted".to_owned());
        };
        let supervisor_slot = reserve_supervisor_slot(task_id)
            .ok_or_else(|| "crawler process supervisor capacity is full".to_owned())?;
        let (command_tx, command_rx) = mpsc::sync_channel(COMMAND_CAPACITY);
        let (result_tx, result_rx) = mpsc::sync_channel(RESULT_CAPACITY);
        let (terminal_tx, terminal_rx) = mpsc::sync_channel(1);
        let stopping = Arc::new(AtomicBool::new(false));
        let pending_results = Arc::new(AtomicUsize::new(0));
        let worker_stopping = Arc::clone(&stopping);
        let worker_pending_results = Arc::clone(&pending_results);
        let spawn = thread::Builder::new()
            .name(format!("siftivra-crawler-{}", task_id.0))
            .spawn(move || {
                run_worker(
                    command_rx,
                    result_tx,
                    worker_stopping,
                    worker_pending_results,
                    shared_waker,
                );
                let _ = terminal_tx.send(WorkerTerminal {
                    task_id,
                    exit: WorkerExit::Stopped,
                });
            });
        let join = match spawn {
            Ok(join) => join,
            Err(error) => {
                release_supervisor_slot(supervisor_slot, task_id);
                return Err(format!("crawler worker spawn failed: {error}"));
            }
        };

        eprintln!("crawler worker started task_id={}", task_id.0);
        Ok(Self {
            task_id,
            commands: command_tx,
            results: Some(result_rx),
            terminal: Some(terminal_rx),
            join: Some(join),
            stopping,
            pending_results,
            supervisor_slot,
        })
    }

    pub(crate) fn new_request_control(
        &self,
        ticket: Ticket,
        spec: &CrawlerRequestSpec,
    ) -> Result<CrawlerRequestControl, String> {
        let request_id =
            next_request_id().ok_or_else(|| "crawler request ID exhausted".to_owned())?;
        CrawlerRequestControl::new(ticket, request_id, spec)
    }

    pub(crate) fn submit(
        &self,
        control: &CrawlerRequestControl,
        spec: CrawlerRequestSpec,
    ) -> Result<(), &'static str> {
        let request = CrawlRequest {
            ticket: control.ticket,
            request_id: control.request_id,
            endpoint_request_ids: control.endpoints.iter().map(|(_, id)| *id).collect(),
            cancelled: Arc::clone(&control.cancelled),
            spec,
        };
        match self.commands.try_send(Command::Run(Box::new(request))) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err("crawler worker command queue is full"),
            Err(TrySendError::Disconnected(_)) => Err("crawler worker has stopped"),
        }
    }

    pub(crate) fn try_event(&self) -> Result<Option<CrawlerWorkerEvent>, &'static str> {
        let Some(results) = &self.results else {
            return Err("crawler worker result receiver is closed");
        };
        match results.try_recv() {
            Ok(event) => {
                self.pending_results.fetch_sub(1, Ordering::AcqRel);
                Ok(Some(event))
            }
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => {
                Err("crawler worker stopped before publishing a result")
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_event(&self, timeout: Duration) -> Result<CrawlerWorkerEvent, &'static str> {
        let Some(results) = &self.results else {
            return Err("crawler worker result receiver is closed");
        };
        match results.recv_timeout(timeout) {
            Ok(event) => {
                self.pending_results.fetch_sub(1, Ordering::AcqRel);
                Ok(event)
            }
            Err(RecvTimeoutError::Timeout) => Err("crawler worker result timed out"),
            Err(RecvTimeoutError::Disconnected) => {
                Err("crawler worker stopped before publishing a result")
            }
        }
    }

    pub(crate) fn has_pending_result(&self) -> bool {
        self.pending_results.load(Ordering::Acquire) > 0
    }

    #[cfg(test)]
    pub(crate) fn task_id(&self) -> TaskId {
        self.task_id
    }

    pub(crate) fn request_stop(&self) {
        self.stopping.store(true, Ordering::Release);
        let _ = self.commands.try_send(Command::Stop);
    }

    /// Closes the receiver before returning the join handle. This unblocks a
    /// worker that is trying to publish a terminal result during shutdown.
    pub(crate) fn into_join(mut self) -> (TaskId, usize, Receiver<WorkerTerminal>, JoinHandle<()>) {
        self.request_stop();
        self.results.take();
        let terminal = self
            .terminal
            .take()
            .expect("crawler worker owns its terminal receiver");
        let join = self
            .join
            .take()
            .expect("crawler worker owns its join handle");
        (self.task_id, self.supervisor_slot, terminal, join)
    }
}

impl Drop for CrawlerWorker {
    fn drop(&mut self) {
        let Some(join) = self.join.take() else {
            return;
        };
        self.request_stop();
        store_unreaped(
            self.supervisor_slot,
            self.task_id,
            join,
            "worker owner dropped before join",
        );
    }
}

fn run_worker(
    commands: Receiver<Command>,
    results: SyncSender<CrawlerWorkerEvent>,
    stopping: Arc<AtomicBool>,
    pending_results: Arc<AtomicUsize>,
    shared_waker: Arc<Mutex<Option<Waker>>>,
) {
    let mut refresh_state = refresh_state::Reservations::default();
    while !stopping.load(Ordering::Acquire) {
        let command = match commands.recv() {
            Ok(command) => command,
            Err(_) => break,
        };
        match command {
            Command::Stop => break,
            Command::Run(request) if stopping.load(Ordering::Acquire) => {
                drop(request);
                break;
            }
            Command::Run(mut request) => {
                let ticket = request.ticket;
                let request_id = request.request_id;
                let (result, accepted_state) = catch_unwind(AssertUnwindSafe(|| {
                    refresh_state.prepare(&mut request)?;
                    let result = execute_request(&mut request);
                    let accepted_state = refresh_state.finish(&request);
                    Ok::<_, CrawlerBatchError>((result, accepted_state))
                }))
                .unwrap_or_else(|_| {
                    Err(CrawlerBatchError::Failed(
                        "crawler worker panicked while handling a request".to_owned(),
                    ))
                })
                .unwrap_or_else(|error| (Err(error), None));
                let event = CrawlerWorkerEvent {
                    ticket,
                    request_id,
                    result,
                    refresh_state: accepted_state,
                };
                pending_results.fetch_add(1, Ordering::AcqRel);
                if results.send(event).is_err() {
                    pending_results.fetch_sub(1, Ordering::AcqRel);
                    break;
                }
                wake(&shared_waker);
            }
        }
    }
}

fn wake(shared_waker: &Mutex<Option<Waker>>) {
    let waker = shared_waker
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if let Some(waker) = waker {
        let _ = catch_unwind(AssertUnwindSafe(|| waker()));
    }
}

fn notify_cleanup_observer(observer: Option<SyncSender<CleanupReport>>, report: CleanupReport) {
    if let Some(observer) = observer {
        let _ = observer.try_send(report);
    }
}

fn store_unreaped(supervisor_slot: usize, task_id: TaskId, join: JoinHandle<()>, reason: &str) {
    eprintln!(
        "crawler worker unreaped task_id={} reason={reason} owner=process-supervisor slot={supervisor_slot}",
        task_id.0,
    );
    {
        let mut supervisor = lock_supervisor();
        supervisor[supervisor_slot] = SupervisorEntry::Unreaped(UnreapedTask {
            task_id,
            join: Some(join),
        });
    }
    // The reserved slot remains occupied until a non-UI coordinator joins
    // the exact worker. A failed coordinator spawn leaves the handle owned.
    let started = thread::Builder::new()
        .name(format!("siftivra-crawler-reap-{}", task_id.0))
        .spawn(move || reap_unresolved_worker(supervisor_slot, task_id));
    if started.is_err() {
        eprintln!(
            "crawler join coordinator could not start task_id={}",
            task_id.0
        );
    }
}

fn reap_unresolved_worker(slot: usize, task_id: TaskId) {
    let join = {
        let mut supervisor = lock_supervisor();
        match &mut supervisor[slot] {
            SupervisorEntry::Unreaped(task) if task.task_id == task_id => task.join.take(),
            _ => None,
        }
    };
    let Some(join) = join else { return };
    let succeeded = join.join().is_ok();
    eprintln!(
        "crawler worker joined task_id={} succeeded={succeeded}",
        task_id.0
    );
    let mut supervisor = lock_supervisor();
    if matches!(&supervisor[slot], SupervisorEntry::Unreaped(task) if task.task_id == task_id) {
        supervisor[slot] = SupervisorEntry::Joined { task_id, succeeded };
    }
}

fn lock_supervisor() -> MutexGuard<'static, [SupervisorEntry; MAX_SUPERVISED_WORKERS]> {
    PROCESS_SUPERVISOR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn reserve_supervisor_slot(task_id: TaskId) -> Option<usize> {
    let mut supervisor = lock_supervisor();
    let Some(slot) = supervisor.iter().position(|entry| {
        matches!(
            entry,
            SupervisorEntry::Vacant | SupervisorEntry::Joined { .. }
        )
    }) else {
        for entry in supervisor.iter() {
            if let SupervisorEntry::Unreaped(task) = entry {
                eprintln!(
                    "crawler worker start rejected unreaped_task_id={} finished={}",
                    task.task_id.0,
                    task.join.as_ref().is_some_and(JoinHandle::is_finished)
                );
            }
        }
        return None;
    };
    if let SupervisorEntry::Joined { task_id, succeeded } = supervisor[slot] {
        eprintln!(
            "crawler supervisor reclaims joined task_id={} succeeded={succeeded}",
            task_id.0
        );
    }
    supervisor[slot] = SupervisorEntry::Active(task_id);
    Some(slot)
}

fn release_supervisor_slot(slot: usize, task_id: TaskId) {
    let mut supervisor = lock_supervisor();
    if matches!(supervisor.get(slot), Some(SupervisorEntry::Active(owner)) if *owner == task_id) {
        supervisor[slot] = SupervisorEntry::Vacant;
    }
}

fn next_task_id() -> Option<TaskId> {
    next_identity(&NEXT_TASK_ID).map(TaskId)
}

fn next_request_id() -> Option<CrawlerRequestId> {
    next_identity(&NEXT_REQUEST_ID)
}

fn next_identity(counter: &AtomicU64) -> Option<u64> {
    counter
        .try_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
            current.checked_add(1)
        })
        .ok()
}

#[cfg(test)]
#[path = "crawler_worker_tests.rs"]
pub(crate) mod tests;
