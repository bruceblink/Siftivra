use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use siftivra_core::reading::ReadingStatus;
use siftivra_storage::{STORAGE_KEY_BYTES, StorageKey, StorageScope};

use crate::key_provider::{KeyProviderError, MemoryKeyProvider, StorageKeyProvider};
use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker::{self, Event, SendError};
use crate::state::State;

static TEMP_DATABASE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TempDatabase {
    path: PathBuf,
}

impl TempDatabase {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let process = std::process::id();
        loop {
            let sequence = TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "siftivra-worker-{process}-{timestamp}-{sequence}.sqlite"
            ));
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(file) => {
                    drop(file);
                    return Self { path };
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("create temporary worker database: {error}"),
            }
        }
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_file(self.path.with_extension("sqlite-wal"));
        let _ = fs::remove_file(self.path.with_extension("sqlite-shm"));
    }
}

fn scope() -> StorageScope {
    StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("valid worker scope")
}

fn notify() -> reading_persistence_worker::Notify {
    Arc::new(|| {})
}

fn provider() -> Arc<dyn StorageKeyProvider> {
    Arc::new(MemoryKeyProvider::default())
}

struct TrackingKeyProvider {
    key: StorageKey,
    cleared: Arc<AtomicBool>,
}

impl StorageKeyProvider for TrackingKeyProvider {
    fn get_or_create(
        &self,
        _profile: &str,
        _account_scope: &str,
    ) -> Result<StorageKey, KeyProviderError> {
        Ok(self.key.clone())
    }

    fn clear_cached_key(&self) {
        self.cleared.store(true, Ordering::Release);
    }
}

fn wait_event(handle: &reading_persistence_worker::Handle) -> Event {
    for _ in 0..200 {
        if let Some(event) = handle.try_event() {
            return event.event;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("worker did not publish an event")
}

#[test]
fn default_state_does_not_start_persistence_worker() {
    assert!(State::default().reading_persistence.is_none());
}

#[test]
fn worker_hydrates_and_writes_statuses_on_a_background_thread() {
    let database = TempDatabase::new();
    let provider = provider();
    let key = provider.get_or_create("default", "local").unwrap();
    {
        let mut persistence =
            ReadingPersistence::open_encrypted(&database.path, scope(), &key).unwrap();
        persistence
            .set("article-existing", ReadingStatus::Saved, 10)
            .unwrap();
    }

    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        scope(),
        Arc::clone(&provider),
        notify(),
        0,
    );
    let hydrated = match wait_event(&handle) {
        Event::Hydrated(records) => records,
        other => panic!("unexpected first worker event: {}", event_name(&other)),
    };
    assert_eq!(
        hydrated,
        vec![("article-existing".to_owned(), ReadingStatus::Saved)]
    );
    assert!(matches!(wait_event(&handle), Event::Ready));

    handle
        .try_set("article-new".to_owned(), ReadingStatus::Read, 20)
        .unwrap();
    assert!(matches!(wait_event(&handle), Event::WriteApplied));
    drop(handle);

    let reopened = ReadingPersistence::open_encrypted(&database.path, scope(), &key).unwrap();
    assert_eq!(reopened.status("article-new").unwrap(), ReadingStatus::Read);
}

#[test]
fn hydration_does_not_override_a_pre_ready_user_update() {
    let database = TempDatabase::new();
    let provider = provider();
    let key = provider.get_or_create("default", "local").unwrap();
    {
        let mut persistence =
            ReadingPersistence::open_encrypted(&database.path, scope(), &key).unwrap();
        persistence
            .set("article-existing", ReadingStatus::Saved, 10)
            .unwrap();
    }
    let mut state = State {
        reading_persistence: Some(reading_persistence_worker::spawn(
            database.path.clone(),
            scope(),
            Arc::clone(&provider),
            notify(),
            0,
        )),
        reading_hydration_pending: true,
        ..State::default()
    };
    assert!(state.set_reading_status("article-existing", ReadingStatus::Read));

    for _ in 0..200 {
        state.poll_reading_persistence();
        if !state.reading_hydration_pending {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        state.reading_status("article-existing"),
        ReadingStatus::Read
    );
}

#[test]
fn rollover_fences_old_generation_events_and_waits_for_worker_quiesce() {
    let database = TempDatabase::new();
    let provider = provider();
    let key = provider.get_or_create("default", "local").unwrap();
    {
        let mut persistence =
            ReadingPersistence::open_encrypted(&database.path, scope(), &key).unwrap();
        persistence
            .set("article-existing", ReadingStatus::Saved, 10)
            .unwrap();
    }
    let mut state = State {
        reading_persistence: Some(reading_persistence_worker::spawn(
            database.path.clone(),
            scope(),
            Arc::clone(&provider),
            notify(),
            0,
        )),
        reading_hydration_pending: true,
        ..State::default()
    };
    assert_eq!(state.persistence_generation, 0);
    assert_eq!(state.rollover_persistence_session(), 1);
    assert!(!state.reading_hydration_pending);

    for _ in 0..200 {
        state.poll_reading_persistence();
        if state.persistence_workers_quiesced() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(state.persistence_workers_quiesced());
    assert_eq!(state.persistence_generation, 1);
    assert_eq!(state.reading_status("article-existing"), ReadingStatus::Unread);
}

#[test]
fn hydration_override_limit_rejects_without_queueing_the_extra_write() {
    let mut state = State {
        reading_hydration_pending: true,
        ..State::default()
    };
    for index in 0..256 {
        assert!(state.set_reading_status(
            &format!("article-{index}"),
            ReadingStatus::Saved
        ));
    }
    assert!(!state.set_reading_status("article-overflow", ReadingStatus::Saved));
    assert_eq!(state.reading_pending_overrides.len(), 256);
    assert_eq!(
        state.reading_status("article-overflow"),
        ReadingStatus::Unread
    );
}

#[test]
fn worker_open_failure_is_visible_and_stops_later_writes() {
    let path = std::env::temp_dir();
    let handle = reading_persistence_worker::spawn(path, scope(), provider(), notify(), 0);
    assert!(matches!(wait_event(&handle), Event::Error(_)));
    assert_eq!(handle.try_stop(), Err(SendError::WorkerStopped));
    for _ in 0..100 {
        if handle.try_set("article".to_owned(), ReadingStatus::Saved, 10)
            == Err(SendError::WorkerStopped)
        {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("failed worker still accepted commands")
}

#[test]
fn worker_stop_drains_writes_rejects_follow_up_commands_and_clears_provider_cache() {
    let database = TempDatabase::new();
    let cleared = Arc::new(AtomicBool::new(false));
    let provider: Arc<dyn StorageKeyProvider> = Arc::new(TrackingKeyProvider {
        key: StorageKey::from_bytes(&[0xA7; STORAGE_KEY_BYTES]).expect("valid test key"),
        cleared: Arc::clone(&cleared),
    });
    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        scope(),
        provider,
        notify(),
        0,
    );
    assert!(matches!(wait_event(&handle), Event::Hydrated(_)));
    assert!(matches!(wait_event(&handle), Event::Ready));

    handle
        .try_set("queued-article".to_owned(), ReadingStatus::Read, 20)
        .expect("write should be queued before stop");
    assert_eq!(handle.try_stop(), Ok(()));
    assert_eq!(
        handle.try_set("after-stop".to_owned(), ReadingStatus::Saved, 30),
        Err(SendError::WorkerStopped)
    );

    assert!(matches!(wait_event(&handle), Event::WriteApplied));
    assert!(matches!(wait_event(&handle), Event::Stopped));
    for _ in 0..200 {
        if cleared.load(Ordering::Acquire) {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(cleared.load(Ordering::Acquire));
    assert_eq!(handle.try_stop(), Err(SendError::WorkerStopped));
}

fn event_name(event: &Event) -> &'static str {
    match event {
        Event::Hydrated(_) => "hydrated",
        Event::Ready => "ready",
        Event::WriteApplied => "write-applied",
        Event::Stopped => "stopped",
        Event::Error(_) => "error",
    }
}

