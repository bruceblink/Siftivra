use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use siftivra_core::reading::{ReadingScope, ReadingStatus};
use siftivra_storage::{ReadingOutbox, StorageError};

use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker::{self, Notify};
use crate::reading_persistence_worker::{Event, SendError};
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
        let sequence = TEMP_DATABASE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "siftivra-outbox-worker-{}-{timestamp}-{sequence}.sqlite",
            std::process::id()
        ));
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("create temporary worker database");
        drop(file);
        Self { path }
    }
}

impl Drop for TempDatabase {
    fn drop(&mut self) {
        for suffix in [
            "",
            "-wal",
            "-shm",
            ".reading-outbox.sqlite",
            ".reading-outbox.sqlite-wal",
            ".reading-outbox.sqlite-shm",
        ] {
            let mut path = self.path.as_os_str().to_owned();
            path.push(suffix);
            let _ = fs::remove_file(PathBuf::from(path));
        }
    }
}

fn scope() -> siftivra_storage::StorageScope {
    siftivra_storage::StorageScope::new("desktop", "v1", "local", "default", "reading")
        .expect("valid worker scope")
}

fn reading_scope(node_scope: &str) -> ReadingScope {
    ReadingScope::new(node_scope, "local", "default").expect("valid reading scope")
}

fn notify() -> Notify {
    Arc::new(|| {})
}

fn event_name(event: &Event) -> &'static str {
    match event {
        Event::Hydrated(_) => "hydrated",
        Event::ScopeHydrated { .. } => "scope-hydrated",
        Event::HydrationPending { .. } => "hydration-pending",
        Event::Ready => "ready",
        Event::OutboxOnly { .. } => "outbox-only",
        Event::WriteQueued { .. } => "write-queued",
        Event::WriteApplied { .. } => "write-applied",
        Event::WriteUnknown { .. } => "write-unknown",
        Event::WriteFailed { .. } => "write-failed",
        Event::WriteWorkerFailed { .. } => "write-worker-failed",
        Event::PendingApplied { .. } => "pending-applied",
        Event::RecoveryUnknown { .. } => "recovery-unknown",
        Event::Stopped => "stopped",
        Event::Error(_) => "error",
    }
}

fn next_event(handle: &reading_persistence_worker::Handle) -> Event {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(event) = handle.try_event() {
            return event.event;
        }
        assert!(Instant::now() < deadline, "worker event timed out");
        thread::sleep(Duration::from_millis(1));
    }
}

fn outbox_path(database_path: &std::path::Path) -> std::path::PathBuf {
    let mut name = database_path
        .file_name()
        .expect("temporary database has a file name")
        .to_owned();
    name.push(".reading-outbox.sqlite");
    database_path.with_file_name(name)
}

#[test]
fn locked_main_store_keeps_durable_outbox_pending_then_hydrates_after_reopen() {
    let database = TempDatabase::new();
    drop(
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("bootstrap the paired profile"),
    );
    let lock = Connection::open(&database.path).expect("open main store lock connection");
    lock.execute_batch("BEGIN IMMEDIATE")
        .expect("hold the main store write lock");

    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        11,
    );
    assert!(matches!(next_event(&handle), Event::Hydrated(_)));
    match next_event(&handle) {
        Event::Ready => {}
        Event::HydrationPending {
            pair_verified: false,
            ..
        } => assert!(matches!(next_event(&handle), Event::OutboxOnly { .. })),
        other => panic!("unexpected startup state: {}", event_name(&other)),
    }
    handle
        .try_set(
            reading_scope("desktop"),
            "locked-article".to_owned(),
            ReadingStatus::Saved,
            50,
            51,
        )
        .expect("bounded command queue accepts the update");
    assert!(matches!(
        next_event(&handle),
        Event::WriteQueued {
            mutation_id: 51,
            ..
        }
    ));
    assert!(matches!(next_event(&handle), Event::OutboxOnly { .. }));

    let main_row_count: i64 = Connection::open(&database.path)
        .expect("open a read-only view of the unchanged main store")
        .query_row(
            "SELECT COUNT(*) FROM reading_state WHERE article_key = 'locked-article'",
            [],
            |row| row.get(0),
        )
        .expect("read main-store state while its write lock is held");
    assert_eq!(main_row_count, 0, "Outbox-only state was not applied");
    lock.execute_batch("ROLLBACK")
        .expect("release the main store write lock");

    handle.try_stop().expect("queue worker stop");
    assert!(matches!(next_event(&handle), Event::Stopped));
    drop(handle);

    let persistence =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("reopen matching pair");
    let hydration = persistence
        .hydrate_with_pending(&reading_scope("desktop"))
        .expect("overlay pending state after pair verification");
    assert!(hydration.pair_verified);
    assert_eq!(hydration.pending.len(), 1);
    assert_eq!(hydration.records[0].2, ReadingStatus::Saved);
    drop(persistence);

    let replay_worker = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        15,
    );
    assert!(matches!(
        next_event(&replay_worker),
        Event::Hydrated(records)
            if records.iter().any(|(_, key, status)| {
                key == "locked-article" && *status == ReadingStatus::Saved
            })
    ));
    assert!(matches!(next_event(&replay_worker), Event::Ready));
    assert!(matches!(
        next_event(&replay_worker),
        Event::PendingApplied { pending }
            if pending.article_key == "locked-article" && pending.status == ReadingStatus::Saved
    ));
    replay_worker.try_stop().expect("stop replay worker");
    assert!(matches!(next_event(&replay_worker), Event::Stopped));
    drop(replay_worker);

    let persisted = ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
        .expect("verify replay receipt and acknowledged Outbox operation");
    assert!(
        persisted
            .hydrate_with_pending(&reading_scope("desktop"))
            .expect("hydrate after startup replay")
            .pending
            .is_empty()
    );
}

#[test]
fn missing_main_store_accepts_outbox_state_without_creating_or_overlaying_main() {
    let database = TempDatabase::new();
    drop(
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("bootstrap the pair before removing the main file"),
    );
    fs::remove_file(&database.path).expect("remove only this synthetic main database");

    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        12,
    );
    assert!(matches!(next_event(&handle), Event::Hydrated(records) if records.is_empty()));
    assert!(matches!(
        next_event(&handle),
        Event::HydrationPending {
            pair_verified: false,
            ..
        }
    ));
    assert!(matches!(next_event(&handle), Event::OutboxOnly { .. }));
    handle
        .try_set(
            reading_scope("desktop"),
            "missing-main-article".to_owned(),
            ReadingStatus::Read,
            60,
            61,
        )
        .expect("Outbox-only worker accepts reading update");
    assert!(matches!(
        next_event(&handle),
        Event::WriteQueued {
            mutation_id: 61,
            ..
        }
    ));
    assert!(matches!(next_event(&handle), Event::OutboxOnly { .. }));
    assert!(
        !database.path.exists(),
        "worker does not recreate the main store"
    );
    handle.try_stop().expect("queue worker stop");
    assert!(matches!(next_event(&handle), Event::Stopped));
    drop(handle);

    let persistence =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("reopen Outbox while main store remains missing");
    let hydration = persistence
        .hydrate_with_pending(&reading_scope("desktop"))
        .expect("read separate pending status");
    assert!(!hydration.pair_verified);
    assert!(hydration.records.is_empty());
    assert_eq!(hydration.pending.len(), 1);
    assert!(!database.path.exists());
}

#[test]
fn pair_mismatch_after_outbox_only_stops_before_new_admission() {
    let database = TempDatabase::new();
    drop(
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("bootstrap the target pair"),
    );
    fs::remove_file(&database.path).expect("simulate missing main store");
    let replacement = TempDatabase::new();
    drop(
        ReadingPersistence::open_for_profile(&replacement.path, &reading_scope("desktop"))
            .expect("create a different synthetic pair"),
    );

    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        13,
    );
    assert!(matches!(next_event(&handle), Event::Hydrated(records) if records.is_empty()));
    assert!(matches!(
        next_event(&handle),
        Event::HydrationPending {
            pair_verified: false,
            ..
        }
    ));
    assert!(matches!(next_event(&handle), Event::OutboxOnly { .. }));
    fs::copy(&replacement.path, &database.path)
        .expect("replace missing main with a different pairing identity");
    handle
        .try_set(
            reading_scope("desktop"),
            "mismatched-main-article".to_owned(),
            ReadingStatus::Hidden,
            70,
            71,
        )
        .expect("command can reach recovery check");
    assert!(matches!(next_event(&handle), Event::Error(_)));
    drop(handle);

    let outbox = ReadingOutbox::open_for_profile(&database.path)
        .expect("open the preserved Outbox despite main mismatch");
    assert!(
        outbox
            .pending()
            .expect("read pending operations")
            .is_empty()
    );
    drop(outbox);
    assert!(matches!(
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop")),
        Err(StorageError::OutboxPairMismatch)
    ));
}

#[test]
fn closed_event_receiver_releases_a_worker_blocked_on_the_bounded_channel() {
    let database = TempDatabase::new();
    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        14,
    );
    let terminated = handle.termination_signal();
    drop(handle);

    let deadline = Instant::now() + Duration::from_secs(2);
    while !terminated.load(std::sync::atomic::Ordering::Acquire) {
        assert!(
            Instant::now() < deadline,
            "worker did not release after receiver close"
        );
        thread::yield_now();
    }
}

#[test]
fn event_backpressure_preserves_every_accepted_write_until_the_receiver_drains() {
    let database = TempDatabase::new();
    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        16,
    );
    let mut accepted = Vec::new();
    let mut queue_full = false;
    for mutation_id in 1..=96 {
        match handle.try_set(
            reading_scope("desktop"),
            format!("bounded-{mutation_id}"),
            ReadingStatus::Read,
            100 + i64::try_from(mutation_id).expect("small test revision"),
            mutation_id,
        ) {
            Ok(()) => accepted.push(mutation_id),
            Err(SendError::QueueFull) => {
                queue_full = true;
                break;
            }
            Err(SendError::WorkerStopped) => panic!("worker stopped before receiving commands"),
        }
    }
    assert!(
        queue_full,
        "bounded command queue reports capacity exhaustion"
    );
    thread::sleep(Duration::from_millis(20));

    let mut queued = std::collections::BTreeSet::new();
    let mut applied = std::collections::BTreeSet::new();
    let deadline = Instant::now() + Duration::from_secs(5);
    while applied.len() < accepted.len() {
        assert!(Instant::now() < deadline, "worker lost a write event");
        match handle.try_event().map(|event| event.event) {
            Some(Event::WriteQueued { mutation_id, .. }) => {
                assert!(queued.insert(mutation_id), "duplicate queued event");
            }
            Some(Event::WriteApplied { mutation_id, .. }) => {
                assert!(applied.insert(mutation_id), "duplicate applied event");
            }
            Some(Event::Hydrated(_) | Event::Ready) => {}
            Some(event) => panic!(
                "unexpected event under backpressure: {}",
                event_name(&event)
            ),
            None => thread::sleep(Duration::from_millis(1)),
        }
    }
    let expected = accepted
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(queued, expected);
    assert_eq!(applied, expected);
    handle
        .try_stop()
        .expect("all accepted commands have drained");
    assert!(matches!(next_event(&handle), Event::Stopped));
}

#[test]
fn command_queue_full_is_visible_and_rejects_the_unadmitted_update() {
    let database = TempDatabase::new();
    let handle = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        17,
    );
    let mut state = State {
        persistence_path: Some(database.path.clone()),
        persistence_state: PersistenceState::Ready,
        persistence_generation: 17,
        reading_persistence_ready: true,
        history_persistence_ready: true,
        reading_persistence: Some(handle),
        ..State::default()
    };
    let mut full = false;
    for mutation_id in 1..=96 {
        let result = state
            .reading_persistence
            .as_ref()
            .expect("worker remains installed")
            .try_set(
                reading_scope("desktop"),
                format!("queued-before-full-{mutation_id}"),
                ReadingStatus::Read,
                200 + i64::try_from(mutation_id).expect("small synthetic update time"),
                mutation_id,
            );
        if result == Err(SendError::QueueFull) {
            full = true;
            break;
        }
    }
    assert!(full, "worker exposes the bounded command capacity");
    thread::sleep(Duration::from_millis(20));
    let mut blocked_again = false;
    for mutation_id in 100..=196 {
        if state
            .reading_persistence
            .as_ref()
            .expect("worker remains installed")
            .try_set(
                reading_scope("desktop"),
                format!("queued-after-recovery-{mutation_id}"),
                ReadingStatus::Read,
                300 + i64::try_from(mutation_id).expect("small synthetic update time"),
                mutation_id,
            )
            == Err(SendError::QueueFull)
        {
            blocked_again = true;
            break;
        }
    }
    assert!(blocked_again, "event backpressure fills the queue again");
    assert!(!state.set_reading_status("rejected-after-full", ReadingStatus::Saved));
    assert_eq!(
        state.reading_persistence_error.as_deref(),
        Some("reading persistence queue is full")
    );
    assert_eq!(
        state.reading_status("rejected-after-full"),
        ReadingStatus::Unread
    );
}

fn pending_unread_after_saved_revision(database: &TempDatabase) -> TempDatabase {
    {
        let mut persistence =
            ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
                .expect("bootstrap paired profile");
        persistence
            .set("tombstone-article", ReadingStatus::Saved, 80)
            .expect("apply saved state");
    }
    let stale_profile = TempDatabase::new();
    fs::copy(
        outbox_path(&database.path),
        outbox_path(&stale_profile.path),
    )
    .expect("copy sidecar before later accepted main revisions");
    let mut stale_outbox = ReadingOutbox::open_for_profile(&stale_profile.path)
        .expect("open the copied sidecar at its own profile path");
    stale_outbox
        .admit(
            &scope(),
            "tombstone-article",
            siftivra_storage::ReadingStatus::Unread,
            81,
        )
        .expect("create a valid pending unread revision");
    drop(stale_outbox);
    stale_profile
}

fn install_stale_sidecar(database: &TempDatabase, stale_profile: &TempDatabase) {
    fs::remove_file(outbox_path(&database.path)).expect("replace only the synthetic sidecar");
    fs::copy(
        outbox_path(&stale_profile.path),
        outbox_path(&database.path),
    )
    .expect("install the older pending Outbox state");
}

fn set_main_state(database: &TempDatabase, status: ReadingStatus, updated_at_ms: i64) {
    let mut persistence =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("open the matching pair for an accepted higher revision");
    persistence
        .set("tombstone-article", status, updated_at_ms)
        .expect("apply main revision through the persistence API");
}

#[test]
fn unread_tombstone_overlays_the_matching_main_state() {
    let database = TempDatabase::new();
    let stale_profile = pending_unread_after_saved_revision(&database);
    install_stale_sidecar(&database, &stale_profile);

    let persistence =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("attach matching pair");
    let hydration = persistence
        .hydrate_with_pending(&reading_scope("desktop"))
        .expect("overlay unread tombstone newer than the main state");
    assert!(
        !hydration
            .records
            .iter()
            .any(|(_, key, _)| key == "tombstone-article")
    );
}

#[test]
fn same_revision_conflict_does_not_overlay_the_pending_state() {
    let database = TempDatabase::new();
    let stale_profile = pending_unread_after_saved_revision(&database);
    set_main_state(&database, ReadingStatus::Read, 82);
    install_stale_sidecar(&database, &stale_profile);

    let worker = reading_persistence_worker::spawn(
        database.path.clone(),
        reading_scope("desktop"),
        notify(),
        18,
    );
    assert!(
        matches!(next_event(&worker), Event::Error(error) if error.contains("OutboxOperationConflict"))
    );
    drop(worker);

    let outbox = ReadingOutbox::open_for_profile(&database.path)
        .expect("pending operation remains after fail-closed replay");
    assert_eq!(outbox.pending().expect("read pending operation").len(), 1);
    drop(outbox);
    let persistence =
        ReadingPersistence::open_for_profile(&database.path, &reading_scope("desktop"))
            .expect("pair remains openable for recovery UI");
    assert!(matches!(
        persistence.hydrate_with_pending(&reading_scope("desktop")),
        Err(StorageError::OutboxOperationConflict)
    ));
}

#[path = "reading_persistence_outbox_worker_tests/revisions.rs"]
mod revisions;
