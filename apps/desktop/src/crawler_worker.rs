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
use std::time::Duration;

use rune::{QuitCleanup, Tx, Waker};
use siftivra_core::feed::FeedItem;
use siftivra_core::refresh::Ticket;
use siftivra_crawler_transport::{CrawlerRequestId, CrawlerRuntime};

use crate::crawler_outcome::outcome_to_feed_result;
use crate::remote_feed_result::RemoteFeedResult;
use crate::state::State;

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
    join: JoinHandle<()>,
}

enum SupervisorEntry {
    Vacant,
    Active(TaskId),
    Unreaped(UnreapedTask),
}

struct CrawlRequest {
    ticket: Ticket,
    request_id: CrawlerRequestId,
    runtime: CrawlerRuntime,
    source_id: String,
    endpoint_id: String,
    now_millis: u64,
    observed_at_millis: u64,
    next_cursor: Option<String>,
    previous_items: Vec<FeedItem>,
}

enum Command {
    Run(Box<CrawlRequest>),
    Stop,
}

pub(crate) struct CrawlerRequestSpec {
    pub(crate) runtime: CrawlerRuntime,
    pub(crate) source_id: String,
    pub(crate) endpoint_id: String,
    pub(crate) now_millis: u64,
    pub(crate) observed_at_millis: u64,
    pub(crate) previous_items: Vec<FeedItem>,
}

pub(crate) struct CrawlerWorkerEvent {
    pub(crate) ticket: Ticket,
    pub(crate) request_id: CrawlerRequestId,
    pub(crate) result: Result<RemoteFeedResult, String>,
}

/// A caller-owned control for one request. Cancellation is cooperative. The
/// ticket remains the final guard against a mock or blocking getter returning
/// a late success after the UI has moved on.
pub(crate) struct CrawlerRequestControl {
    ticket: Ticket,
    pub(crate) request_id: CrawlerRequestId,
    runtime: CrawlerRuntime,
}

impl CrawlerRequestControl {
    fn new(ticket: Ticket, request_id: CrawlerRequestId, runtime: CrawlerRuntime) -> Self {
        Self {
            ticket,
            request_id,
            runtime,
        }
    }

    pub(crate) fn cancel_and_fence(&self) {
        self.runtime.cancel_request(self.request_id);
        self.runtime.fence_request(self.request_id);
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
}

struct CleanupWork {
    task_id: TaskId,
    supervisor_slot: usize,
    terminal: Receiver<WorkerTerminal>,
    join: JoinHandle<()>,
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
        runtime: CrawlerRuntime,
    ) -> Result<CrawlerRequestControl, String> {
        let request_id = next_request_id()
            .ok_or_else(|| "crawler request ID exhausted".to_owned())?;
        Ok(CrawlerRequestControl::new(ticket, request_id, runtime))
    }

    pub(crate) fn submit(
        &self,
        control: &CrawlerRequestControl,
        spec: CrawlerRequestSpec,
    ) -> Result<(), &'static str> {
        let request = CrawlRequest {
            ticket: control.ticket,
            request_id: control.request_id,
            runtime: spec.runtime,
            source_id: spec.source_id,
            endpoint_id: spec.endpoint_id,
            now_millis: spec.now_millis,
            observed_at_millis: spec.observed_at_millis,
            next_cursor: None,
            previous_items: spec.previous_items,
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
            Err(TryRecvError::Disconnected) => Err("crawler worker stopped before publishing a result"),
        }
    }

    #[cfg(test)]
    pub(crate) fn wait_event(
        &self,
        timeout: Duration,
    ) -> Result<CrawlerWorkerEvent, &'static str> {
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
    pub(crate) fn into_join(
        mut self,
    ) -> (TaskId, usize, Receiver<WorkerTerminal>, JoinHandle<()>) {
        self.request_stop();
        self.results.take();
        let terminal = self
            .terminal
            .take()
            .expect("crawler worker owns its terminal receiver");
        let join = self.join.take().expect("crawler worker owns its join handle");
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
            Command::Run(request) => {
                let ticket = request.ticket;
                let request_id = request.request_id;
                let event = catch_unwind(AssertUnwindSafe(|| execute_request(*request)))
                    .unwrap_or_else(|_| CrawlerWorkerEvent {
                        ticket,
                        request_id,
                        result: Err("crawler worker panicked while handling a request".to_owned()),
                    });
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

fn execute_request(request: CrawlRequest) -> CrawlerWorkerEvent {
    let result = request
        .runtime
        .clone()
        .run_once(
            &request.source_id,
            &request.endpoint_id,
            request.now_millis,
            Some(request.request_id),
            request.next_cursor.as_deref(),
        )
        .map_err(|error| error.to_string())
        .and_then(|outcome| {
            outcome_to_feed_result(&outcome, &request.previous_items, request.observed_at_millis)
        });
    CrawlerWorkerEvent {
        ticket: request.ticket,
        request_id: request.request_id,
        result,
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

/// Rune invokes this only after an accepted interactive quit. The worker
/// handle moves to a cleanup thread, which owns the bounded quit token while
/// it waits and records the actual join result.
pub(crate) fn on_quit_cleanup(state: &mut State, cleanup: QuitCleanup, _tx: &mut Tx) {
    state.prepare_crawler_quit();
    let Some((task_id, supervisor_slot, terminal, join)) = state.take_crawler_worker_join() else {
        cleanup.finish();
        return;
    };
    #[cfg(test)]
    let observer = state.crawler_cleanup_observer.take();
    #[cfg(not(test))]
    let observer = None;
    let work = Arc::new(Mutex::new(Some(CleanupWork {
        task_id,
        supervisor_slot,
        terminal,
        join,
        cleanup,
        observer,
    })));
    let worker_work = Arc::clone(&work);
    let spawned = thread::Builder::new()
        .name(format!("siftivra-crawler-cleanup-{}", task_id.0))
        .spawn(move || {
            let Some(work) = take_cleanup_work(&worker_work) else {
                return;
            };
            wait_and_join(work);
        });
    if spawned.is_err()
        && let Some(work) = take_cleanup_work(&work)
    {
        store_unreaped(
            work.supervisor_slot,
            work.task_id,
            work.join,
            "interactive cleanup thread could not start",
        );
        work.cleanup.finish();
        notify_cleanup_observer(
            work.observer,
            CleanupReport {
                task_id: work.task_id,
                reaped: false,
                timed_out: false,
            },
        );
    }
}

pub(crate) fn transfer_session_end_worker(state: &mut State) {
    state.prepare_crawler_quit();
    if let Some((task_id, supervisor_slot, _terminal, join)) = state.take_crawler_worker_join() {
        store_unreaped(
            supervisor_slot,
            task_id,
            join,
            "session end did not wait for crawler worker",
        );
    }
}

fn take_cleanup_work(work: &Mutex<Option<CleanupWork>>) -> Option<CleanupWork> {
    work.lock().unwrap_or_else(PoisonError::into_inner).take()
}

fn wait_and_join(work: CleanupWork) {
    let CleanupWork {
        task_id,
        supervisor_slot,
        terminal,
        join,
        cleanup,
        observer,
    } = work;
    match terminal.recv_timeout(INTERACTIVE_QUIT_BUDGET) {
        Err(RecvTimeoutError::Timeout) => {
            eprintln!("crawler worker unreaped at quit deadline task_id={}", task_id.0);
            store_unreaped(
                supervisor_slot,
                task_id,
                join,
                "interactive quit deadline expired",
            );
            cleanup.finish();
            notify_cleanup_observer(
                observer,
                CleanupReport {
                    task_id,
                    reaped: false,
                    timed_out: true,
                },
            );
            return;
        }
        Ok(terminal) => {
            eprintln!(
                "crawler worker terminal task_id={} exit={:?}",
                terminal.task_id.0, terminal.exit
            );
        }
        Err(RecvTimeoutError::Disconnected) => {
            eprintln!("crawler worker terminal channel closed task_id={}", task_id.0);
        }
    }
    match join.join() {
        Ok(()) => eprintln!("crawler worker reaped task_id={} result=ok", task_id.0),
        Err(_) => eprintln!("crawler worker reaped task_id={} result=panic", task_id.0),
    }
    release_supervisor_slot(supervisor_slot, task_id);
    cleanup.finish();
    notify_cleanup_observer(
        observer,
        CleanupReport {
            task_id,
            reaped: true,
            timed_out: false,
        },
    );
}

fn notify_cleanup_observer(
    observer: Option<SyncSender<CleanupReport>>,
    report: CleanupReport,
) {
    if let Some(observer) = observer {
        let _ = observer.try_send(report);
    }
}

fn store_unreaped(supervisor_slot: usize, task_id: TaskId, join: JoinHandle<()>, reason: &str) {
    eprintln!(
        "crawler worker unreaped task_id={} reason={reason} owner=process-supervisor slot={supervisor_slot}",
        task_id.0,
    );
    let mut supervisor = lock_supervisor();
    // `supervisor_slot` is reserved before the thread starts and stays owned
    // until this exact JoinHandle is joined or stored here.
    supervisor[supervisor_slot] = SupervisorEntry::Unreaped(UnreapedTask { task_id, join });
}

fn lock_supervisor() -> MutexGuard<'static, [SupervisorEntry; MAX_SUPERVISED_WORKERS]> {
    PROCESS_SUPERVISOR
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn reserve_supervisor_slot(task_id: TaskId) -> Option<usize> {
    let mut supervisor = lock_supervisor();
    let Some(slot) = supervisor
        .iter()
        .position(|entry| matches!(entry, SupervisorEntry::Vacant))
    else {
        for entry in supervisor.iter() {
            if let SupervisorEntry::Unreaped(task) = entry {
                eprintln!(
                    "crawler worker start rejected unreaped_task_id={} finished={}",
                    task.task_id.0,
                    task.join.is_finished()
                );
            }
        }
        return None;
    };
    supervisor[slot] = SupervisorEntry::Active(task_id);
    Some(slot)
}

fn release_supervisor_slot(slot: usize, task_id: TaskId) {
    let mut supervisor = lock_supervisor();
    if matches!(supervisor.get(slot), Some(SupervisorEntry::Active(owner)) if *owner == task_id)
        || matches!(supervisor.get(slot), Some(SupervisorEntry::Unreaped(task)) if task.task_id == task_id)
    {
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
