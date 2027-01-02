//! Coordinates crawler and persistence joins under the application quit deadline.

use super::*;

/// Rune invokes this only after an accepted interactive quit. The worker
/// handle moves to a cleanup thread, which owns the bounded quit token while
/// it waits and records the actual join result.
pub(crate) fn on_quit_cleanup(state: &mut State, cleanup: QuitCleanup, _tx: &mut Tx) {
    state.prepare_crawler_quit();
    let remote = state.stop_remote_workers();
    let reader = state.stop_reader_identity();
    let persistence = state.take_persistence_join_watches();
    let preview = state.briefing.preview.take();
    let crawler = state.take_crawler_worker_join();
    if preview.is_none()
        && crawler.is_none()
        && persistence.is_empty()
        && remote.is_empty()
        && !reader
    {
        cleanup.finish();
        return;
    }
    #[cfg(test)]
    let observer = state.crawler_cleanup_observer.take();
    #[cfg(not(test))]
    let observer = None;
    let work = Arc::new(Mutex::new(Some(CleanupWork {
        crawler,
        preview,
        reader,
        persistence,
        remote,
        deadline: Instant::now() + INTERACTIVE_QUIT_BUDGET,
        cleanup,
        observer,
    })));
    let worker_work = Arc::clone(&work);
    let spawned = thread::Builder::new()
        .name("siftivra-application-cleanup".to_owned())
        .spawn(move || {
            let Some(work) = take_cleanup_work(&worker_work) else {
                return;
            };
            wait_and_join(work);
        });
    if spawned.is_err()
        && let Some(work) = take_cleanup_work(&work)
    {
        let task_id = work.crawler.as_ref().map(|crawler| crawler.task_id);
        if let Some(CrawlerJoin {
            task_id,
            slot,
            supervisor,
            join,
            ..
        }) = work.crawler
        {
            supervisor.store_unreaped(
                slot,
                task_id,
                join,
                "interactive cleanup thread could not start",
            );
        }
        let _ = wait_for_joins(&work.persistence, Instant::now());
        let _ = wait_for_joins(&work.remote, Instant::now());
        work.cleanup.finish();
        if let Some(task_id) = task_id {
            notify_cleanup_observer(
                work.observer,
                CleanupReport {
                    task_id,
                    reaped: false,
                    timed_out: false,
                    succeeded: false,
                },
            );
        }
    }
}

pub(crate) fn transfer_session_end_worker(state: &mut State) {
    state.briefing.preview.take();
    state.prepare_crawler_quit();
    let remote = state.stop_remote_workers();
    state.stop_reader_identity();
    let watches = state.take_persistence_join_watches();
    let _ = wait_for_joins(&watches, Instant::now());
    let _ = wait_for_joins(&remote, Instant::now());
    if let Some(CrawlerJoin {
        task_id,
        slot: supervisor_slot,
        supervisor,
        join,
        ..
    }) = state.take_crawler_worker_join()
    {
        supervisor.store_unreaped(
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
        crawler,
        preview,
        reader,
        persistence,
        remote,
        deadline,
        cleanup,
        observer,
    } = work;
    if reader {
        crate::state::reap_reader_identity(deadline);
    }
    if let Some(crawler) = crawler {
        join_crawler_at_deadline(crawler, deadline, observer);
    }
    if let Some(task) = preview {
        task.drain(deadline);
    }
    if !wait_for_joins(&persistence, deadline) {
        eprintln!("application persistence cleanup incomplete; inspect worker join results");
    }
    if !wait_for_joins(&remote, deadline) {
        eprintln!("application remote read cleanup incomplete; inspect worker join results");
    }
    cleanup.finish();
}

pub(super) fn join_crawler_at_deadline(
    crawler: CrawlerJoin,
    deadline: Instant,
    observer: Option<SyncSender<CleanupReport>>,
) {
    let CrawlerJoin {
        task_id,
        slot: supervisor_slot,
        supervisor,
        terminal,
        join,
    } = crawler;
    match terminal.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Err(RecvTimeoutError::Timeout) => {
            report_crawler_timeout(&supervisor, task_id, supervisor_slot, join, observer);
            return;
        }
        Ok(terminal) => {
            eprintln!(
                "crawler worker terminal task_id={} exit={:?}",
                terminal.task_id.0, terminal.exit
            );
        }
        Err(RecvTimeoutError::Disconnected) => {
            eprintln!(
                "crawler worker terminal channel closed task_id={}",
                task_id.0
            );
        }
    }
    // A terminal message precedes thread return. Destructors can still run
    // after it, so the join itself must remain within the shared deadline.
    while !join.is_finished() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            report_crawler_timeout(&supervisor, task_id, supervisor_slot, join, observer);
            return;
        }
        thread::sleep(remaining.min(Duration::from_millis(2)));
    }
    let succeeded = join.join().is_ok();
    if succeeded {
        eprintln!("crawler worker reaped task_id={} result=ok", task_id.0);
    } else {
        eprintln!("crawler worker reaped task_id={} result=panic", task_id.0);
    }
    supervisor.release(supervisor_slot, task_id);
    notify_cleanup_observer(
        observer,
        CleanupReport {
            task_id,
            reaped: true,
            timed_out: false,
            succeeded,
        },
    );
}

fn report_crawler_timeout(
    supervisor: &CrawlerSupervisor,
    task_id: TaskId,
    slot: usize,
    join: JoinHandle<()>,
    observer: Option<SyncSender<CleanupReport>>,
) {
    supervisor.store_unreaped(slot, task_id, join, "interactive quit deadline expired");
    notify_cleanup_observer(
        observer,
        CleanupReport {
            task_id,
            reaped: false,
            timed_out: true,
            succeeded: false,
        },
    );
}
