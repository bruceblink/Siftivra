//! Process-wide bounded crawler ownership; tests use isolated instances.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

const MAX_SUPERVISED_WORKERS: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TaskId(pub(super) u64);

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

#[derive(Clone)]
pub(crate) struct CrawlerSupervisor(Arc<Mutex<[SupervisorEntry; MAX_SUPERVISED_WORKERS]>>);

impl Default for CrawlerSupervisor {
    fn default() -> Self {
        #[cfg(not(test))]
        {
            static PROCESS_SUPERVISOR: std::sync::LazyLock<CrawlerSupervisor> =
                std::sync::LazyLock::new(CrawlerSupervisor::new);
            PROCESS_SUPERVISOR.clone()
        }
        #[cfg(test)]
        {
            Self::new()
        }
    }
}

impl CrawlerSupervisor {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(
            [const { SupervisorEntry::Vacant }; MAX_SUPERVISED_WORKERS],
        )))
    }
    pub(super) fn store_unreaped(
        &self,
        supervisor_slot: usize,
        task_id: TaskId,
        join: JoinHandle<()>,
        reason: &str,
    ) {
        eprintln!(
            "crawler worker unreaped task_id={} reason={reason} owner=process-supervisor slot={supervisor_slot}",
            task_id.0,
        );
        {
            let mut supervisor = self.lock();
            supervisor[supervisor_slot] = SupervisorEntry::Unreaped(UnreapedTask {
                task_id,
                join: Some(join),
            });
        }
        // The reserved slot remains occupied until a non-UI coordinator joins
        // the exact worker. A failed coordinator spawn leaves the handle owned.
        let supervisor = self.clone();
        let started = thread::Builder::new()
            .name(format!("siftivra-crawler-reap-{}", task_id.0))
            .spawn(move || supervisor.reap_unresolved_worker(supervisor_slot, task_id));
        if started.is_err() {
            eprintln!(
                "crawler join coordinator could not start task_id={}",
                task_id.0
            );
        }
    }

    fn reap_unresolved_worker(&self, slot: usize, task_id: TaskId) {
        let join = {
            let mut supervisor = self.lock();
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
        let mut supervisor = self.lock();
        if matches!(&supervisor[slot], SupervisorEntry::Unreaped(task) if task.task_id == task_id) {
            supervisor[slot] = SupervisorEntry::Joined { task_id, succeeded };
        }
    }

    fn lock(&self) -> MutexGuard<'_, [SupervisorEntry; MAX_SUPERVISED_WORKERS]> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    // All crawler lanes share the same process budget. Ownership transfers
    // to the caller only on successful spawn; release only after join.
    pub(super) fn spawn_task(
        &self,
        run: impl FnOnce(TaskId) + Send + 'static,
    ) -> Result<(TaskId, usize, JoinHandle<()>), String> {
        let Some(task_id) = super::next_task_id() else {
            return Err("crawler task ID exhausted".to_owned());
        };
        let supervisor_slot = self
            .reserve(task_id)
            .ok_or_else(|| "crawler process supervisor capacity is full".to_owned())?;
        thread::Builder::new()
            .name(format!("siftivra-crawler-{}", task_id.0))
            .spawn(move || run(task_id))
            .map(|join| (task_id, supervisor_slot, join))
            .map_err(|error| {
                self.release(supervisor_slot, task_id);
                format!("crawler worker spawn failed: {error}")
            })
    }

    pub(super) fn reserve(&self, task_id: TaskId) -> Option<usize> {
        let mut supervisor = self.lock();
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

    pub(super) fn release(&self, slot: usize, task_id: TaskId) {
        let mut supervisor = self.lock();
        if matches!(supervisor.get(slot), Some(SupervisorEntry::Active(owner)) if *owner == task_id)
        {
            supervisor[slot] = SupervisorEntry::Vacant;
        }
    }

    #[cfg(test)]
    pub(crate) fn unreaped_task_snapshot(&self) -> Vec<(TaskId, bool)> {
        self.lock()
            .iter()
            .filter_map(|entry| match entry {
                SupervisorEntry::Unreaped(task) => Some((task.task_id, false)),
                SupervisorEntry::Vacant
                | SupervisorEntry::Active(_)
                | SupervisorEntry::Joined { .. } => None,
            })
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn reap_unreaped_for_test(&self) -> Option<(TaskId, bool)> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        loop {
            let mut supervisor = self.lock();
            if let Some(slot) = supervisor
                .iter()
                .position(|entry| matches!(entry, SupervisorEntry::Joined { .. }))
            {
                let entry = std::mem::replace(&mut supervisor[slot], SupervisorEntry::Vacant);
                if let SupervisorEntry::Joined { task_id, succeeded } = entry {
                    return Some((task_id, succeeded));
                }
                unreachable!("joined supervisor slot changed under lock");
            }
            drop(supervisor);
            if std::time::Instant::now() >= deadline {
                return None;
            }
            std::thread::yield_now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_fixtures_do_not_compete_but_shared_owners_keep_two_slots() {
        let first = CrawlerSupervisor::default();
        let shared = first.clone();
        let independent = CrawlerSupervisor::default();
        let a = first.reserve(TaskId(1)).unwrap();
        let b = shared.reserve(TaskId(2)).unwrap();
        assert_ne!(a, b);
        assert_eq!(first.reserve(TaskId(3)), None);
        assert!(independent.reserve(TaskId(4)).is_some());

        // A stale owner cannot release another task's slot.
        shared.release(a, TaskId(2));
        assert_eq!(first.reserve(TaskId(3)), None);
        shared.release(a, TaskId(1));
        assert_eq!(first.reserve(TaskId(3)), Some(a));
        first.release(a, TaskId(3));
        shared.release(b, TaskId(2));
    }

    #[test]
    fn unresolved_worker_keeps_its_shared_slot_until_actual_join() {
        let first = CrawlerSupervisor::default();
        let shared = first.clone();
        let independent = CrawlerSupervisor::default();
        let a = first.reserve(TaskId(1)).unwrap();
        let b = shared.reserve(TaskId(2)).unwrap();
        let (release, blocked) = std::sync::mpsc::channel();
        let worker = thread::spawn(move || blocked.recv().unwrap());
        first.store_unreaped(a, TaskId(1), worker, "synthetic unresolved worker");
        assert_eq!(shared.unreaped_task_snapshot(), vec![(TaskId(1), false)]);
        assert!(independent.unreaped_task_snapshot().is_empty());
        assert_eq!(shared.reserve(TaskId(3)), None);
        drop(first);
        release.send(()).unwrap();
        assert_eq!(shared.reap_unreaped_for_test(), Some((TaskId(1), true)));
        assert_eq!(shared.reserve(TaskId(3)), Some(a));
        shared.release(a, TaskId(3));
        shared.release(b, TaskId(2));
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    use siftivra_crawler::SourceRegistry;
    use siftivra_crawler_transport::PreviewSlot;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn preview_uses_shared_capacity_and_discards_a_late_policy_error() {
        let supervisor = CrawlerSupervisor::default();
        let refresh = supervisor.reserve(TaskId(0)).unwrap();
        let mut slot = PreviewSlot::default();
        let preview = slot.begin_native(7);
        let (tx, rx) = sync_channel(1);
        let (release, barrier) = sync_channel(1);
        let (id, index, join) = supervisor
            .spawn_task(move |_| {
                barrier
                    .recv_timeout(std::time::Duration::from_secs(5))
                    .unwrap();
                tx.send(preview.read(&SourceRegistry::default(), "missing", "rss", 1))
                    .unwrap();
            })
            .unwrap();
        assert!(supervisor.spawn_task(|_| panic!("no capacity")).is_err());
        slot.clear();
        release.send(()).unwrap();
        join.join().unwrap();
        supervisor.release(index, id);
        assert!(slot.accept(rx.try_recv().unwrap()).is_none());
        assert_eq!(supervisor.reserve(TaskId(0xFFFF)), Some(index));
        supervisor.release(index, TaskId(0xFFFF));
        supervisor.release(refresh, TaskId(0));
    }
}
