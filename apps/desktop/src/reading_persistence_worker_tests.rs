use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use siftivra_core::reading::{ReadingScope, ReadingStatus};
use siftivra_storage::StorageScope;

use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker::{self, Event, SendError};
use crate::state::{PersistenceState, State};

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
    StorageScope::new("desktop", "v1", "local", "default", "reading").expect("valid worker scope")
}

fn reading_scope(node_scope: &str) -> ReadingScope {
    ReadingScope::new(node_scope, "local", "default").expect("valid reading scope")
}

fn notify() -> reading_persistence_worker::Notify {
    Arc::new(|| {})
}

fn blocking_path() -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "siftivra-worker-blocker-{}-{}",
        std::process::id(),
        TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&path).expect("create directory at database path");
    path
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
    let state = State::default();
    assert!(state.reading_persistence.is_none());
    assert_eq!(state.persistence_state, PersistenceState::SessionOnly);
}

#[test]
fn worker_hydrates_and_writes_statuses_on_a_background_thread() {
    let database = TempDatabase::new();
    {
        let mut persistence = ReadingPersistence::open(&database.path, scope()).unwrap();
        persistence
            .set("article-existing", ReadingStatus::Saved, 10)
            .unwrap();
    }

    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        0,
    );
    let hydrated = match wait_event(&handle) {
        Event::Hydrated(records) => records,
        other => panic!("unexpected first worker event: {}", event_name(&other)),
    };
    assert_eq!(
        hydrated,
        vec![(
            reading_scope("desktop"),
            "article-existing".to_owned(),
            ReadingStatus::Saved,
        )]
    );
    assert!(matches!(wait_event(&handle), Event::Ready));

    handle
        .try_set(
            reading_scope("desktop"),
            "article-new".to_owned(),
            ReadingStatus::Read,
            20,
            1,
        )
        .unwrap();
    assert!(matches!(
        wait_event(&handle),
        Event::WriteApplied { mutation_id: 1 }
    ));
    drop(handle);

    let reopened = ReadingPersistence::open(&database.path, scope()).unwrap();
    assert_eq!(reopened.status("article-new").unwrap(), ReadingStatus::Read);
}

#[test]
fn worker_hydrates_and_writes_same_article_key_in_multiple_endpoint_scopes() {
    let database = TempDatabase::new();
    let local_scope = reading_scope("desktop");
    let first_endpoint_scope = reading_scope("desktop-endpoint-v1:first");
    let second_endpoint_scope = reading_scope("desktop-endpoint-v1:second");
    {
        let mut persistence = ReadingPersistence::open_for_profile(&database.path, &local_scope)
            .expect("open explicit profile");
        persistence
            .set_for_scope(&local_scope, "shared-article", ReadingStatus::Saved, 10)
            .unwrap();
        persistence
            .set_for_scope(
                &first_endpoint_scope,
                "shared-article",
                ReadingStatus::Hidden,
                20,
            )
            .unwrap();
    }

    let mut state = State {
        reading_scope: second_endpoint_scope.clone(),
        persistence_state: PersistenceState::Ready,
        persistence_path: Some(database.path.clone()),
        reading_persistence_ready: true,
        history_persistence_ready: true,
        reading_persistence: Some(reading_persistence_worker::spawn(
            database.path.clone(),
            local_scope.clone(),
            notify(),
            0,
        )),
        reading_hydration_pending: true,
        ..State::default()
    };
    assert!(state.set_reading_status("shared-article", ReadingStatus::Read));

    for _ in 0..200 {
        state.poll_reading_persistence();
        if !state.reading_hydration_pending
            && state.reading_pending_updates.is_empty()
            && state.reading_status("shared-article") == ReadingStatus::Read
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let article = siftivra_core::reading::ArticleKey::new("shared-article")
        .expect("shared article key is valid");
    assert_eq!(
        state.reading_store.status(&local_scope, &article),
        ReadingStatus::Saved
    );
    assert_eq!(
        state.reading_store.status(&first_endpoint_scope, &article),
        ReadingStatus::Hidden
    );
    assert_eq!(state.reading_status("shared-article"), ReadingStatus::Read);

    state.rollover_persistence_session();
    for _ in 0..200 {
        state.poll_reading_persistence();
        if state.persistence_workers_quiesced() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(state.persistence_workers_quiesced());

    let reopened_local = ReadingPersistence::open_for_profile(&database.path, &local_scope)
        .expect("reopen local scope");
    let reopened_first =
        ReadingPersistence::open_for_profile(&database.path, &first_endpoint_scope)
            .expect("reopen first endpoint scope");
    let reopened_second =
        ReadingPersistence::open_for_profile(&database.path, &second_endpoint_scope)
            .expect("reopen second endpoint scope");
    assert_eq!(
        reopened_local.status("shared-article").unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(
        reopened_first.status("shared-article").unwrap(),
        ReadingStatus::Hidden
    );
    assert_eq!(
        reopened_second.status("shared-article").unwrap(),
        ReadingStatus::Read
    );
}

#[test]
fn hydration_does_not_override_a_pre_ready_user_update() {
    let database = TempDatabase::new();
    {
        let mut persistence = ReadingPersistence::open(&database.path, scope()).unwrap();
        persistence
            .set("article-existing", ReadingStatus::Saved, 10)
            .unwrap();
    }
    let mut state = State {
        persistence_state: PersistenceState::Ready,
        persistence_path: Some(database.path.clone()),
        reading_persistence_ready: true,
        history_persistence_ready: true,
        reading_persistence: Some(reading_persistence_worker::spawn(
            database.path.clone(),
            reading_scope("desktop"),
            notify(),
            0,
        )),
        reading_hydration_pending: true,
        ..State::default()
    };
    assert!(state.set_reading_status("article-existing", ReadingStatus::Read));

    for _ in 0..200 {
        state.poll_reading_persistence();
        if !state.reading_hydration_pending && state.reading_pending_updates.is_empty() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        state.reading_status("article-existing"),
        ReadingStatus::Read
    );
    assert!(state.reading_pending_updates.is_empty());
}

#[test]
fn rollover_fences_old_generation_events_and_waits_for_worker_quiesce() {
    let database = TempDatabase::new();
    {
        let mut persistence = ReadingPersistence::open(&database.path, scope()).unwrap();
        persistence
            .set("article-existing", ReadingStatus::Saved, 10)
            .unwrap();
    }
    let mut state = State {
        reading_persistence: Some(reading_persistence_worker::spawn(
            database.path.clone(),
            reading_scope("desktop"),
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
    assert_eq!(
        state.reading_status("article-existing"),
        ReadingStatus::Unread
    );
}

#[test]
fn hydration_override_limit_rejects_without_queueing_the_extra_write() {
    let mut state = State {
        reading_hydration_pending: true,
        ..State::default()
    };
    for index in 0..256 {
        assert!(state.set_reading_status(&format!("article-{index}"), ReadingStatus::Saved));
    }
    assert!(!state.set_reading_status("article-overflow", ReadingStatus::Saved));
    assert_eq!(state.reading_pending_updates.len(), 256);
    assert_eq!(
        state.reading_status("article-overflow"),
        ReadingStatus::Unread
    );
}

#[test]
fn worker_open_failure_is_visible_and_stops_later_writes() {
    let path = std::env::temp_dir();
    let handle = reading_persistence_worker::spawn(path, reading_scope("desktop"), notify(), 0);
    assert!(matches!(wait_event(&handle), Event::Error(_)));
    assert_eq!(handle.try_stop(), Err(SendError::WorkerStopped));
    for _ in 0..100 {
        if handle.try_set(
            reading_scope("desktop"),
            "article".to_owned(),
            ReadingStatus::Saved,
            10,
            1,
        ) == Err(SendError::WorkerStopped)
        {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
    panic!("failed worker still accepted commands")
}

#[test]
fn unavailable_persistence_can_retry_after_path_is_fixed() {
    let database = TempDatabase::new();
    let invalid_path = std::env::temp_dir();
    let mut state = State {
        persistence_path: Some(invalid_path.clone()),
        persistence_notify: Some(notify()),
        ..State::default()
    };
    assert!(state.start_persistence_workers(invalid_path, notify()));
    for _ in 0..200 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_state == PersistenceState::Unavailable
            && state.persistence_workers_quiesced()
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.persistence_state, PersistenceState::Unavailable);
    assert!(state.persistence_workers_quiesced());

    state.persistence_path = Some(database.path.clone());
    assert!(state.retry_persistence());
    for _ in 0..400 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_state == PersistenceState::Ready {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.persistence_state, PersistenceState::Ready);
    assert!(state.set_reading_status("retry-article", ReadingStatus::Saved));
    for _ in 0..200 {
        state.poll_reading_persistence();
        if state.reading_persistence_error.is_none() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    state.rollover_persistence_session();
    for _ in 0..200 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_workers_quiesced() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    let reopened = ReadingPersistence::open(&database.path, scope()).unwrap();
    assert_eq!(
        reopened.status("retry-article").unwrap(),
        ReadingStatus::Saved
    );
}

#[test]
fn unavailable_storage_retry_preserves_a_user_reading_update() {
    let database = TempDatabase::new();
    let local_scope = reading_scope("desktop");
    let endpoint_scope = reading_scope("desktop-endpoint-v1:retry");
    {
        let mut persistence =
            ReadingPersistence::open_for_profile(&database.path, &local_scope).unwrap();
        for (article_key, status) in [
            ("retry-save", ReadingStatus::Read),
            ("retry-clear", ReadingStatus::Saved),
            ("retry-latest", ReadingStatus::Read),
            ("shared-article", ReadingStatus::Read),
        ] {
            persistence.set(article_key, status, 10).unwrap();
        }
    }
    {
        let mut persistence =
            ReadingPersistence::open_for_profile(&database.path, &endpoint_scope).unwrap();
        persistence
            .set("shared-article", ReadingStatus::Saved, 10)
            .unwrap();
    }

    let invalid_path = blocking_path();
    let mut state = State {
        persistence_path: Some(invalid_path.clone()),
        persistence_notify: Some(notify()),
        ..State::default()
    };
    assert!(state.start_persistence_workers(invalid_path.clone(), notify()));
    for _ in 0..200 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_state == PersistenceState::Unavailable
            && state.persistence_workers_quiesced()
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.persistence_state, PersistenceState::Unavailable);
    assert!(state.persistence_workers_quiesced());

    assert!(state.set_reading_status("retry-save", ReadingStatus::Saved));
    assert!(state.set_reading_status("retry-clear", ReadingStatus::Unread));
    assert!(state.set_reading_status("retry-latest", ReadingStatus::Saved));
    assert!(state.set_reading_status("retry-latest", ReadingStatus::Hidden));
    assert!(state.set_reading_status("shared-article", ReadingStatus::Hidden));
    state.use_reading_scope(endpoint_scope.clone());
    assert!(state.set_reading_status("shared-article", ReadingStatus::Read));
    state.use_reading_scope(local_scope.clone());
    assert_eq!(state.reading_status("retry-save"), ReadingStatus::Saved);

    fs::remove_dir(&invalid_path).expect("remove blocking directory");
    state.persistence_path = Some(database.path.clone());
    assert!(state.retry_persistence());
    for _ in 0..400 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_state == PersistenceState::Ready
            && state.reading_pending_updates.is_empty()
        {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(state.persistence_state, PersistenceState::Ready);
    assert!(state.reading_pending_updates.is_empty());
    assert_eq!(state.reading_status("retry-save"), ReadingStatus::Saved);
    assert_eq!(state.reading_status("retry-clear"), ReadingStatus::Unread);
    assert_eq!(state.reading_status("retry-latest"), ReadingStatus::Hidden);
    state.use_reading_scope(endpoint_scope.clone());
    assert_eq!(state.reading_status("shared-article"), ReadingStatus::Read);
    state.use_reading_scope(local_scope.clone());

    state.rollover_persistence_session();
    for _ in 0..200 {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        if state.persistence_workers_quiesced() {
            break;
        }
        thread::sleep(Duration::from_millis(1));
    }
    assert!(state.persistence_workers_quiesced());
    let reopened_local =
        ReadingPersistence::open_for_profile(&database.path, &local_scope).unwrap();
    let reopened_endpoint =
        ReadingPersistence::open_for_profile(&database.path, &endpoint_scope).unwrap();
    assert_eq!(
        reopened_local.status("retry-save").unwrap(),
        ReadingStatus::Saved
    );
    assert_eq!(
        reopened_local.status("retry-clear").unwrap(),
        ReadingStatus::Unread
    );
    assert_eq!(
        reopened_local.status("retry-latest").unwrap(),
        ReadingStatus::Hidden
    );
    assert_eq!(
        reopened_local.status("shared-article").unwrap(),
        ReadingStatus::Hidden
    );
    assert_eq!(
        reopened_endpoint.status("shared-article").unwrap(),
        ReadingStatus::Read
    );
}

#[test]
fn retry_persistence_requires_an_explicit_unavailable_path() {
    let mut state = State::default();
    assert!(!state.retry_persistence());

    state.persistence_state = PersistenceState::Unavailable;
    assert!(!state.retry_persistence());
}

#[test]
fn worker_stop_drains_writes_and_rejects_follow_up_commands() {
    let database = TempDatabase::new();
    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        0,
    );
    assert!(matches!(wait_event(&handle), Event::Hydrated(_)));
    assert!(matches!(wait_event(&handle), Event::Ready));

    handle
        .try_set(
            reading_scope("desktop"),
            "queued-article".to_owned(),
            ReadingStatus::Read,
            20,
            7,
        )
        .expect("write should be queued before stop");
    assert_eq!(handle.try_stop(), Ok(()));
    assert_eq!(
        handle.try_set(
            reading_scope("desktop"),
            "after-stop".to_owned(),
            ReadingStatus::Saved,
            30,
            8,
        ),
        Err(SendError::WorkerStopped)
    );

    assert!(matches!(
        wait_event(&handle),
        Event::WriteApplied { mutation_id: 7 }
    ));
    assert!(matches!(wait_event(&handle), Event::Stopped));
    assert_eq!(handle.try_stop(), Err(SendError::WorkerStopped));
    let reopened = ReadingPersistence::open(&database.path, scope()).unwrap();
    assert_eq!(
        reopened.status("queued-article").unwrap(),
        ReadingStatus::Read
    );
}

fn event_name(event: &Event) -> &'static str {
    match event {
        Event::Hydrated(_) => "hydrated",
        Event::Ready => "ready",
        Event::WriteApplied { .. } => "write-applied",
        Event::WriteFailed { .. } => "write-failed",
        Event::Stopped => "stopped",
        Event::Error(_) => "error",
    }
}

#[cfg(test)]
#[path = "reading_persistence_terminal_tests.rs"]
mod terminal_tests;

#[cfg(test)]
#[path = "reading_persistence_worker_tests/quit_guard.rs"]
mod quit_guard;
