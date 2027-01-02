//! Single explicit feed read, independent of subscription and scheduling.
use super::*;
use siftivra_crawler::SourceRegistry;
use siftivra_crawler_transport::{NativePreview, PreviewReply, PreviewSlot};

#[cfg(test)]
fn rejected(request: NativePreview) -> PreviewReply {
    request.read(&SourceRegistry::default(), "absent", "rss", 1)
}

#[test]
fn blocked_preview_drop_fences_and_holds_capacity_until_join() {
    let supervisor = CrawlerSupervisor::default();
    let refresh = supervisor.reserve(TaskId(0)).unwrap();
    let (release, barrier) = mpsc::sync_channel(1);
    let mut task = PreviewTask::start(supervisor.clone(), move |request| {
        barrier.recv_timeout(Duration::from_secs(5)).unwrap();
        rejected(request)
    })
    .unwrap();
    let id = task.id;
    assert!(task.poll().is_none());
    drop(task);
    assert_eq!(supervisor.unreaped_task_snapshot(), [(id, false)]);
    assert!(PreviewTask::start(supervisor.clone(), rejected).is_err());
    release.send(()).unwrap();
    assert_eq!(supervisor.reap_unreaped_for_test(), Some((id, true)));
    supervisor.release(refresh, TaskId(0));
}

#[test]
fn policy_error_and_panic_each_settle_once() {
    let supervisor = CrawlerSupervisor::default();
    for panic in [false, true] {
        let mut task = PreviewTask::start(supervisor.clone(), move |request| {
            assert!(!panic, "synthetic failure");
            rejected(request)
        })
        .unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let result = loop {
            if let Some(outcome) = task.poll() {
                break outcome;
            }
            assert!(Instant::now() < until);
            thread::yield_now();
        };
        assert_eq!(
            result,
            Err(if panic {
                "worker stopped"
            } else {
                "preview rejected"
            })
        );
        assert!(task.poll().is_none());
        assert!(task.slot.outcome().is_none());
        assert!(supervisor.unreaped_task_snapshot().is_empty());
    }
}

pub(crate) struct PreviewTask {
    id: TaskId,
    index: usize,
    supervisor: CrawlerSupervisor,
    slot: PreviewSlot,
    reply: Receiver<PreviewReply>,
    join: Option<JoinHandle<()>>,
}

impl PreviewTask {
    pub(crate) fn read_feed(
        supervisor: CrawlerSupervisor,
        registry: SourceRegistry,
        source: String,
        endpoint: String,
    ) -> Result<Self, String> {
        Self::start(supervisor, move |request| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()
                .and_then(|v| v.as_millis().try_into().ok())
                .unwrap_or(u64::MAX);
            request.read(&registry, &source, &endpoint, now)
        })
    }

    pub(crate) fn outcome(&self) -> Option<&siftivra_crawler::CrawlerOutcome> {
        self.slot.outcome()
    }

    pub(crate) fn cancel(&mut self) {
        self.slot.clear();
    }

    pub(super) fn drain(mut self, deadline: Instant) {
        self.cancel();
        while self.join.as_ref().is_some_and(|join| !join.is_finished()) {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            } // Drop transfers the handle to the supervisor.
            thread::sleep(left.min(Duration::from_millis(2)));
        }
        if let Some(join) = self.join.take() {
            if join.join().is_err() {
                eprintln!("feed preview worker stopped unexpectedly");
            }
            self.supervisor.release(self.index, self.id);
        }
    }

    fn start(
        supervisor: CrawlerSupervisor,
        read: impl FnOnce(NativePreview) -> PreviewReply + Send + 'static,
    ) -> Result<Self, String> {
        let mut slot = PreviewSlot::default();
        let request = slot.begin_native(next_request_id().ok_or("request ID exhausted")?);
        let (tx, reply) = mpsc::sync_channel(1);
        let (id, index, join) = supervisor.spawn_task(move |_| {
            // A closed receiver means its owner cancelled. Never wait for UI acknowledgement.
            let _ = tx.try_send(read(request));
        })?;
        Ok(Self {
            id,
            index,
            supervisor,
            slot,
            reply,
            join: Some(join),
        })
    }

    pub(crate) fn poll(&mut self) -> Option<Result<(), &'static str>> {
        if !self.join.as_ref()?.is_finished() {
            return None;
        }
        let joined = self.join.take()?.join();
        self.supervisor.release(self.index, self.id);
        if joined.is_err() {
            self.slot.clear();
            return Some(Err("worker stopped"));
        }
        let Ok(reply) = self.reply.try_recv() else {
            self.slot.clear();
            return Some(Err("missing reply"));
        };
        Some(match self.slot.accept(reply) {
            Some(Ok(())) => Ok(()),
            Some(Err(_)) => Err("preview rejected"),
            None => Err("stale reply"),
        })
    }
}

impl Drop for PreviewTask {
    fn drop(&mut self) {
        self.slot.clear();
        if let Some(join) = self.join.take() {
            self.supervisor
                .store_unreaped(self.index, self.id, join, "preview cancelled");
        }
    }
}

// Test-only owner for an explicit preview action after the address changes.
#[cfg(test)]
fn replace_preview(
    current: &mut Option<PreviewTask>,
    supervisor: CrawlerSupervisor,
    read: impl FnOnce(NativePreview) -> PreviewReply + Send + 'static,
) -> Result<(), String> {
    // Invalidate the previous address even when admission of its replacement fails.
    *current = None;
    *current = Some(PreviewTask::start(supervisor, read)?);
    Ok(())
}

#[test]
fn busy_replacement_never_keeps_a_previous_address_live() {
    let supervisor = CrawlerSupervisor::default();
    let refresh = supervisor.reserve(TaskId(0)).unwrap();
    let (release, barrier) = mpsc::sync_channel(1);
    let mut current = None;
    replace_preview(&mut current, supervisor.clone(), move |request| {
        barrier.recv_timeout(Duration::from_secs(5)).unwrap();
        rejected(request)
    })
    .unwrap();
    let first = current.as_ref().unwrap().id;
    let (sent, observed) = mpsc::sync_channel(1);
    let result = replace_preview(&mut current, supervisor.clone(), move |request| {
        sent.send(()).unwrap();
        rejected(request)
    });
    let cleared = current.is_none();
    release.send(()).unwrap();
    assert!(result.is_err());
    assert!(cleared, "stale preview owner survived a failed replacement");
    assert_eq!(observed.try_recv(), Err(mpsc::TryRecvError::Disconnected));
    assert_eq!(supervisor.reap_unreaped_for_test(), Some((first, true)));
    replace_preview(&mut current, supervisor.clone(), rejected).unwrap();
    let mut task = current.take().unwrap();
    assert_ne!(task.id, first);
    let until = Instant::now() + Duration::from_secs(5);
    while task.join.as_ref().is_some_and(|join| !join.is_finished()) {
        assert!(Instant::now() < until);
        thread::yield_now();
    }
    assert_eq!(task.poll(), Some(Err("preview rejected")));
    supervisor.release(refresh, TaskId(0));
}

#[cfg(test)]
pub(crate) fn saturate(supervisor: &CrawlerSupervisor) {
    for id in [0, 1] {
        supervisor.reserve(TaskId(id)).unwrap();
    }
}

#[test]
fn quit_preview_drains_completed_or_retains_slow_worker() {
    for slow in [false, true] {
        let supervisor = CrawlerSupervisor::default();
        let (send, recv) = mpsc::sync_channel(1);
        let task = PreviewTask::start(supervisor.clone(), move |request| {
            recv.recv_timeout(Duration::from_secs(5)).unwrap();
            rejected(request)
        })
        .unwrap();
        let id = task.id;
        if slow {
            task.drain(Instant::now());
            assert_eq!(supervisor.unreaped_task_snapshot(), [(id, false)]);
            send.send(()).unwrap();
            assert_eq!(supervisor.reap_unreaped_for_test(), Some((id, true)));
        } else {
            send.send(()).unwrap();
            task.drain(Instant::now() + Duration::from_secs(5));
            assert!(supervisor.unreaped_task_snapshot().is_empty());
        }
        saturate(&supervisor);
    }
}
