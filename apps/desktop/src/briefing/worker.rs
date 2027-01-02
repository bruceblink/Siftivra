//! Application-owned local IO worker. One import and one coalesced save may be
//! pending. The UI never waits for file operations or joins a thread.

use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use siftivra_core::briefing::{Reader, ReaderState};

use crate::persistence_lifecycle::{JoinWatch, WorkerJoin};

use super::{LoadedBriefing, input, profile};

type Result<T> = std::result::Result<T, &'static str>;
type Notify = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
pub(super) struct Updates {
    pub(super) profile: Option<Result<Option<Reader>>>,
    pub(super) imported: Option<Result<LoadedBriefing>>,
    pub(super) saved: Option<(u64, Result<()>)>,
    pub(super) activated: Option<Result<Option<Reader>>>,
}

pub(super) struct ProfileRequest {
    pub(super) path: PathBuf,
    pub(super) scope: String,
    pub(super) create: bool,
    pub(super) reader: ReaderState,
}

#[derive(Default)]
struct Mailbox {
    import: Option<PathBuf>,
    import_busy: bool,
    save: Option<(u64, ReaderState)>,
    activate: Option<ProfileRequest>,
    deactivate: bool,
    stopped: bool,
    updates: Updates,
}

type Shared = Arc<(Mutex<Mailbox>, Condvar)>;

pub(crate) struct BriefingWorker {
    shared: Shared,
    join: WorkerJoin,
}

impl Drop for BriefingWorker {
    fn drop(&mut self) {
        stop_admission(&self.shared);
    }
}

fn lock(shared: &Shared) -> MutexGuard<'_, Mailbox> {
    shared.0.lock().unwrap_or_else(PoisonError::into_inner)
}

fn stop_admission(shared: &Shared) {
    let mut mailbox = lock(shared);
    mailbox.stopped = true;
    mailbox.import = None;
    shared.1.notify_one();
}

impl BriefingWorker {
    pub(super) fn spawn(notify: Notify, path: Option<PathBuf>, scope: String) -> Result<Self> {
        let shared = Arc::new((Mutex::new(Mailbox::default()), Condvar::new()));
        let worker_shared = Arc::clone(&shared);
        let worker_notify = Arc::clone(&notify);
        let join = WorkerJoin::spawn("briefing-local", notify, move || {
            run(worker_shared, worker_notify, path, scope);
        })
        .map_err(|_| "Cannot start the local briefing worker")?;
        Ok(Self { shared, join })
    }

    #[cfg(test)]
    pub(super) fn import(&self, path: PathBuf) -> Result<()> {
        let mut mailbox = lock(&self.shared);
        if mailbox.stopped || mailbox.import_busy {
            return Err("A local import is already pending or the worker has stopped");
        }
        mailbox.import_busy = true;
        mailbox.import = Some(path);
        self.shared.1.notify_one();
        Ok(())
    }

    pub(super) fn save(&self, revision: u64, reader: ReaderState) -> Result<()> {
        let mut mailbox = lock(&self.shared);
        if mailbox.stopped {
            return Err("The local profile worker has stopped");
        }
        mailbox.save = Some((revision, reader));
        self.shared.1.notify_one();
        Ok(())
    }

    pub(super) fn activate(&self, request: ProfileRequest) -> Result<()> {
        let mut mailbox = lock(&self.shared);
        if mailbox.stopped || mailbox.activate.is_some() || mailbox.import_busy {
            return Err("The local worker is busy or stopped");
        }
        mailbox.activate = Some(request);
        self.shared.1.notify_one();
        Ok(())
    }

    pub(super) fn deactivate(&self) {
        let mut mailbox = lock(&self.shared);
        mailbox.deactivate = true;
        self.shared.1.notify_one();
    }

    pub(super) fn take_updates(&self) -> Updates {
        let mut mailbox = lock(&self.shared);
        let updates = std::mem::take(&mut mailbox.updates);
        if updates.imported.is_some() {
            mailbox.import_busy = false;
        }
        updates
    }

    pub(crate) fn shutdown_watch(self) -> JoinWatch {
        stop_admission(&self.shared);
        let watch = self.join.watch();
        self.join.begin_join();
        watch
    }
}

enum Work {
    Import(PathBuf),
    Save(u64, ReaderState),
    Activate(ProfileRequest),
    Deactivate,
    Stop,
}

fn next_work(shared: &Shared) -> Work {
    let mut mailbox = lock(shared);
    loop {
        if let Some((revision, reader)) = mailbox.save.take() {
            return Work::Save(revision, reader);
        }
        if mailbox.deactivate {
            mailbox.deactivate = false;
            return Work::Deactivate;
        }
        if let Some(request) = mailbox.activate.take() {
            return Work::Activate(request);
        }
        if mailbox.stopped {
            return Work::Stop;
        }
        if let Some(path) = mailbox.import.take() {
            return Work::Import(path);
        }
        mailbox = shared
            .1
            .wait(mailbox)
            .unwrap_or_else(PoisonError::into_inner);
    }
}

fn run(shared: Shared, notify: Notify, path: Option<PathBuf>, scope: String) {
    let mut store = if let Some(path) = path {
        match profile::Store::open(&path, &scope) {
            Ok((store, reader)) => {
                lock(&shared).updates.profile = Some(Ok(reader));
                notify();
                Some(store)
            }
            Err(error) => {
                lock(&shared).updates.profile = Some(Err(error));
                notify();
                None
            }
        }
    } else {
        None
    };
    loop {
        match next_work(&shared) {
            Work::Import(path) => {
                let result = if path.is_absolute() {
                    input::load_file(&path)
                } else {
                    Err("Expected an absolute input path")
                };
                let mut mailbox = lock(&shared);
                if !mailbox.stopped {
                    mailbox.updates.imported = Some(result);
                }
            }
            Work::Save(revision, reader) => {
                let result = store
                    .as_mut()
                    .ok_or("Local profile is unavailable")
                    .and_then(|store| store.save(&reader));
                lock(&shared).updates.saved = Some((revision, result));
            }
            Work::Activate(request) => {
                let result = activate(request);
                let result = match result {
                    Ok((new_store, reader)) => {
                        store = Some(new_store);
                        Ok(reader)
                    }
                    Err(error) => Err(error),
                };
                lock(&shared).updates.activated = Some(result);
            }
            Work::Deactivate => {
                store = None;
            }
            Work::Stop => return,
        }
        notify();
    }
}

fn activate(request: ProfileRequest) -> Result<(profile::Store, Option<Reader>)> {
    let (mut store, reader) = profile::Store::open(&request.path, &request.scope)?;
    if request.create {
        if store.exists() {
            return Err("A profile already exists at that path. Open it to use it");
        }
        store.save(&request.reader)?;
        Ok((store, None))
    } else if let Some(reader) = reader {
        Ok((store, Some(reader)))
    } else {
        Err("No profile exists at that path")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_cancels_queued_import_but_drains_accepted_save() {
        let shared = Arc::new((Mutex::new(Mailbox::default()), Condvar::new()));
        {
            let mut mailbox = lock(&shared);
            mailbox.import = Some(PathBuf::from("unused.json"));
            mailbox.import_busy = true;
            mailbox.save = Some((7, Reader::default().state()));
        }
        stop_admission(&shared);
        assert!(matches!(next_work(&shared), Work::Save(7, _)));
        assert!(matches!(next_work(&shared), Work::Stop));
        assert!(lock(&shared).import.is_none());
    }

    #[test]
    fn import_admission_is_one_until_the_result_is_consumed() {
        let (tx, rx) = std::sync::mpsc::channel();
        let worker = BriefingWorker::spawn(
            Arc::new(move || {
                let _ = tx.send(());
            }),
            None,
            "test".into(),
        )
        .unwrap();
        let path = std::env::temp_dir().join(format!("missing-{}.json", uuid::Uuid::new_v4()));
        assert!(worker.import(path.clone()).is_ok());
        assert!(worker.import(path.clone()).is_err());
        rx.recv_timeout(std::time::Duration::from_secs(3)).unwrap();
        assert!(worker.take_updates().imported.unwrap().is_err());
        assert!(worker.take_updates().imported.is_none());
        assert!(worker.import(path).is_ok());
        let watch = worker.shutdown_watch();
        assert!(crate::persistence_lifecycle::wait_for_joins(
            &[watch],
            std::time::Instant::now() + std::time::Duration::from_secs(3)
        ));
    }
}
