use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rune::{AppSpec, Env, QuitCleanupStatus, QuitReason, QuitResponse};
use siftivra_crawler::{CrawlerEndpoint, CrawlerHttpResponse, ResponseValidators};
use siftivra_crawler_transport::{CrawlerGet, CrawlerRequestId, TransportError};

use crate::crawler_opt_in::{
    crawler_opt_in_fixture_scene, crawler_opt_in_fixture_scene_with_getter,
};
use crate::crawler_worker::CrawlerWorker;
use crate::state::{State, on_quit_cleanup, on_quit_request_with_reason};

const WORKER_WAIT: Duration = Duration::from_secs(1);
const RSS: &[u8] = br#"<rss version="2.0"><channel><item><guid>quit-rss</guid><title>Quit cleanup sample</title><link>https://fixture.example/articles/quit</link></item></channel></rss>"#;

#[derive(Debug)]
struct BlockingGet {
    started: Sender<()>,
    release: Mutex<Receiver<()>>,
}

impl CrawlerGet for BlockingGet {
    fn get(
        &self,
        _request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        _validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let _ = self.started.send(());
        self.release
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .recv()
            .expect("test releases the blocked mock getter");
        Ok(CrawlerHttpResponse::ok(endpoint.url.clone(), RSS))
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn headless_runtime(state: State, cleanup_budget: Duration) -> rune::Runtime<State> {
    AppSpec::new("Crawler cleanup test", (120.0, 80.0), State::default, |_, _| rune::el())
        .with_state(state)
        .on_quit_request_with_reason(on_quit_request_with_reason)
        .on_quit_cleanup(cleanup_budget, on_quit_cleanup)
        .headless_runtime((120.0, 80.0), Env::default())
}

#[test]
fn worker_stops_before_first_command_and_reports_a_joined_terminal() {
    let waker = Arc::new(Mutex::new(None));
    let worker = CrawlerWorker::spawn(waker).expect("worker should start");
    let task_id = worker.task_id();
    worker.request_stop();

    let (joined_task_id, reaped) = join_worker_for_test(worker, WORKER_WAIT)
        .expect("stop produces a terminal event");
    assert_eq!(joined_task_id, task_id);
    assert!(reaped);
}

pub(crate) fn unreaped_task_snapshot() -> Vec<(crate::crawler_worker::TaskId, bool)> {
    super::lock_supervisor()
        .iter()
        .filter_map(|entry| match entry {
            super::SupervisorEntry::Unreaped(task) => {
                Some((task.task_id, task.join.is_finished()))
            }
            super::SupervisorEntry::Vacant | super::SupervisorEntry::Active(_) => None,
        })
        .collect()
}

pub(crate) fn reap_unreaped_for_test() -> Option<(crate::crawler_worker::TaskId, bool)> {
    let (slot, task) = {
        let mut supervisor = super::lock_supervisor();
        let slot = supervisor
            .iter()
            .position(|entry| matches!(entry, super::SupervisorEntry::Unreaped(_)))?;
        let entry = std::mem::replace(
            &mut supervisor[slot],
            super::SupervisorEntry::Vacant,
        );
        let super::SupervisorEntry::Unreaped(task) = entry else {
            return None;
        };
        supervisor[slot] = super::SupervisorEntry::Active(task.task_id);
        (slot, task)
    };
    let reaped = task.join.join().is_ok();
    super::release_supervisor_slot(slot, task.task_id);
    Some((task.task_id, reaped))
}

pub(crate) fn join_worker_for_test(
    worker: CrawlerWorker,
    timeout: Duration,
    ) -> Result<(super::TaskId, bool), &'static str> {
    let (task_id, slot, terminal, join) = worker.into_join();
    let terminal_result = terminal.recv_timeout(timeout);
    let join_result = join.join();
    super::release_supervisor_slot(slot, task_id);
    match terminal_result {
        Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            Ok((task_id, join_result.is_ok()))
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
            Err("crawler worker terminal timed out")
        }
    }
}

#[test]
fn rune_headless_quit_cleanup_finishes_after_the_worker_is_joined() {
    let mut state = State::default();
    crawler_opt_in_fixture_scene(&mut state);
    let task_id = state
        .crawler_worker
        .as_ref()
        .expect("synthetic scene starts worker")
        .task_id();
    let (observer_tx, observer_rx) = mpsc::sync_channel(1);
    state.crawler_cleanup_observer = Some(observer_tx);
    let mut runtime = headless_runtime(state, Duration::from_secs(2));
    runtime.frame(0.0);

    assert_eq!(
        runtime.request_quit(QuitReason::User),
        QuitResponse::Quit
    );
    let report = observer_rx
        .recv_timeout(WORKER_WAIT)
        .expect("cleanup reports the actual worker join");
    assert_eq!(report.task_id, task_id);
    assert!(report.reaped);
    assert!(!report.timed_out);
    runtime.frame(0.0);
    assert_eq!(runtime.quit_cleanup_status(), QuitCleanupStatus::Completed);
    assert!(runtime.window_closed());
}

#[test]
fn rune_headless_quit_cleanup_timeout_reports_unreaped_without_waiting_for_the_getter() {
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let getter: Arc<dyn CrawlerGet> = Arc::new(BlockingGet {
        started: started_tx,
        release: Mutex::new(release_rx),
    });
    let mut state = State::default();
    crawler_opt_in_fixture_scene_with_getter(&mut state, getter);
    let task_id = state
        .crawler_worker
        .as_ref()
        .expect("synthetic scene starts worker")
        .task_id();
    started_rx
        .recv_timeout(WORKER_WAIT)
        .expect("mock GET is running before quit");
    let (observer_tx, observer_rx) = mpsc::sync_channel(1);
    state.crawler_cleanup_observer = Some(observer_tx);
    let mut runtime = headless_runtime(state, Duration::from_millis(40));
    runtime.frame(0.0);

    assert_eq!(
        runtime.request_quit(QuitReason::User),
        QuitResponse::Quit
    );
    let report = observer_rx
        .recv_timeout(WORKER_WAIT)
        .expect("cleanup deadline reports the unresolved worker");
    assert_eq!(report.task_id, task_id);
    assert!(!report.reaped);
    assert!(report.timed_out);
    assert_eq!(unreaped_task_snapshot(), vec![(task_id, false)]);
    runtime.frame(0.1);
    assert_eq!(runtime.quit_cleanup_status(), QuitCleanupStatus::Completed);
    assert!(runtime.window_closed());

    release_tx.send(()).expect("release GET after app cleanup completes");
    assert_eq!(reap_unreaped_for_test(), Some((task_id, true)));
}
