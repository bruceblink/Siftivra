use std::fs;
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use siftivra_core::reading::{ArticleKey, ReadingScope, ReadingStatus};
use siftivra_storage::{ReadingOutbox, ReadingStatus as StorageReadingStatus, StorageScope};

use crate::reading_persistence::ReadingPersistence;
use crate::reading_persistence_worker;
use crate::state::{PersistenceState, State};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TempProfile {
    path: PathBuf,
}

impl TempProfile {
    fn new() -> Self {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock after epoch")
            .as_nanos();
        let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "siftivra-outbox-recovery-{}-{timestamp}-{sequence}.sqlite",
            std::process::id()
        ));
        drop(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .expect("create isolated recovery database"),
        );
        Self { path }
    }
}

impl Drop for TempProfile {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.path.with_extension("paused"));
        for suffix in ["", "-wal", "-shm"].into_iter().chain([
            ".reading-outbox.sqlite",
            ".reading-outbox.sqlite-wal",
            ".reading-outbox.sqlite-shm",
        ]) {
            let mut path = self.path.as_os_str().to_owned();
            path.push(suffix);
            let _ = fs::remove_file(PathBuf::from(path));
        }
    }
}

fn reading_scope() -> ReadingScope {
    ReadingScope::new("desktop", "local", "default").expect("valid reading scope")
}

fn storage_scope() -> StorageScope {
    StorageScope::new("desktop", "v1", "local", "default", "reading").expect("valid storage scope")
}

fn outbox_path(database_path: &std::path::Path) -> PathBuf {
    let mut file_name = database_path
        .file_name()
        .expect("temporary profile has a file name")
        .to_owned();
    file_name.push(".reading-outbox.sqlite");
    database_path.with_file_name(file_name)
}

fn wait_for_outbox_state(state: &mut State, ready: impl Fn(&State) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(3);
    while !ready(state) {
        state.poll_reading_persistence();
        state.poll_history_persistence();
        assert!(
            Instant::now() < deadline,
            "reading worker state timeout: state={:?}, pending={}, unknown={}, reading_error={:?}, history_error={:?}, updates={}, workers_quiesced={}",
            state.persistence_state,
            state.reading_outbox_pending.len(),
            state.reading_unknown_operation_ids.len(),
            state.reading_persistence_error,
            state.history_persistence_error,
            state.reading_pending_updates.len(),
            state.persistence_workers_quiesced(),
        );
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn unknown_operation_retry_set_is_bounded_to_the_reading_update_limit() {
    assert_eq!(reading_persistence_worker::MAX_UNKNOWN_OPERATIONS, 256);
    assert!(!reading_persistence_worker::unknown_recovery_capacity_reached(255));
    assert!(reading_persistence_worker::unknown_recovery_capacity_reached(256));
}

#[test]
fn restored_pending_items_remain_visible_then_replay_before_a_new_write() {
    let profile = TempProfile::new();
    {
        let mut persistence = ReadingPersistence::open_for_profile(&profile.path, &reading_scope())
            .expect("bootstrap the synthetic paired profile");
        persistence
            .set_for_scope(
                &reading_scope(),
                "existing-saved",
                ReadingStatus::Saved,
                100,
            )
            .expect("save an existing main-store reading state");
    }
    {
        let mut outbox =
            ReadingOutbox::open_for_profile(&profile.path).expect("open the single Outbox writer");
        outbox
            .admit(
                &storage_scope(),
                "pending-saved",
                StorageReadingStatus::Saved,
                101,
            )
            .expect("queue the first old reading state");
        outbox
            .admit(
                &storage_scope(),
                "pending-read",
                StorageReadingStatus::Read,
                102,
            )
            .expect("queue the second old reading state");
    }

    let paused_main = profile.path.with_extension("paused");
    fs::rename(&profile.path, &paused_main).expect("pause the paired main store");
    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(profile.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(profile.path.clone(), notify));
    wait_for_outbox_state(&mut state, |state| {
        state.persistence_state == PersistenceState::OutboxOnly
            && state.reading_outbox_pending.len() == 2
    });
    assert!(!state.reading_outbox_pair_verified);
    assert_eq!(state.reading_status("pending-saved"), ReadingStatus::Unread);
    assert_eq!(state.reading_status("pending-read"), ReadingStatus::Unread);
    assert_eq!(
        state.reading_outbox_pending[&(reading_scope(), "pending-saved".to_owned())].status,
        ReadingStatus::Saved
    );

    fs::rename(&paused_main, &profile.path).expect("restore the paired main store");
    assert!(state.set_reading_status("new-trigger", ReadingStatus::Hidden));
    wait_for_outbox_state(&mut state, |state| {
        state.reading_pending_updates.is_empty()
            && state.reading_outbox_pending.is_empty()
            && state.reading_status("new-trigger") == ReadingStatus::Hidden
            && state.persistence_state == PersistenceState::Ready
    });

    assert!(state.reading_outbox_pair_verified);
    assert_eq!(state.reading_status("existing-saved"), ReadingStatus::Saved);
    assert_eq!(state.reading_status("pending-saved"), ReadingStatus::Saved);
    assert_eq!(state.reading_status("pending-read"), ReadingStatus::Read);
    let key = ArticleKey::new("pending-saved").expect("valid synthetic article key");
    assert_eq!(
        state.reading_store.status(&reading_scope(), &key),
        ReadingStatus::Saved
    );

    state.rollover_persistence_session();
    wait_for_outbox_state(&mut state, State::persistence_workers_quiesced);
    drop(state);

    let persistence = ReadingPersistence::open_for_profile(&profile.path, &reading_scope())
        .expect("reopen after recovery and ACK");
    assert!(
        persistence
            .hydrate_with_pending(&reading_scope())
            .expect("verify durable reading state after restart")
            .pending
            .is_empty()
    );
}

#[test]
fn outbox_only_state_replays_existing_items_before_accepting_a_new_state() {
    let profile = TempProfile::new();
    drop(
        ReadingPersistence::open_for_profile(&profile.path, &reading_scope())
            .expect("bootstrap the synthetic paired profile"),
    );
    {
        let mut outbox =
            ReadingOutbox::open_for_profile(&profile.path).expect("open the Outbox writer");
        outbox
            .admit(
                &storage_scope(),
                "recover-saved",
                StorageReadingStatus::Saved,
                201,
            )
            .expect("queue the first durable reading state");
        outbox
            .admit(
                &storage_scope(),
                "recover-read",
                StorageReadingStatus::Read,
                202,
            )
            .expect("queue the second durable reading state");
    }

    let paused_main = profile.path.with_extension("paused");
    fs::rename(&profile.path, &paused_main).expect("pause the paired main store");
    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(profile.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(profile.path.clone(), notify));
    wait_for_outbox_state(&mut state, |state| {
        state.persistence_state == PersistenceState::OutboxOnly
            && state.reading_outbox_pending.len() == 2
    });
    assert!(!state.reading_outbox_pair_verified);
    assert_eq!(state.reading_status("recover-saved"), ReadingStatus::Unread);
    assert_eq!(
        state.reading_outbox_pending[&(reading_scope(), "recover-saved".to_owned())].status,
        ReadingStatus::Saved
    );

    fs::rename(&paused_main, &profile.path).expect("restore the paired main store");
    assert!(state.set_reading_status("new-reading", ReadingStatus::Hidden));
    wait_for_outbox_state(&mut state, |state| {
        state.reading_outbox_pending.is_empty()
            && state.reading_pending_updates.is_empty()
            && state.reading_status("new-reading") == ReadingStatus::Hidden
            && state.persistence_state == PersistenceState::Ready
    });
    assert!(state.reading_outbox_pair_verified);
    assert_eq!(state.reading_status("recover-saved"), ReadingStatus::Saved);
    assert_eq!(state.reading_status("recover-read"), ReadingStatus::Read);

    state.rollover_persistence_session();
    wait_for_outbox_state(&mut state, State::persistence_workers_quiesced);
    drop(state);

    let persistence = ReadingPersistence::open_for_profile(&profile.path, &reading_scope())
        .expect("reopen after worker ACK");
    assert!(
        persistence
            .hydrate_with_pending(&reading_scope())
            .expect("verify all three reading states")
            .pending
            .is_empty()
    );
}

#[test]
fn durable_unknown_operation_retries_with_the_original_id_from_normal_ui_state() {
    let profile = TempProfile::new();
    drop(
        ReadingPersistence::open_for_profile(&profile.path, &reading_scope())
            .expect("bootstrap paired profile"),
    );
    Connection::open(&profile.path)
        .expect("open synthetic database to set up deferred-commit failure")
        .execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE retry_parent (id INTEGER PRIMARY KEY);
             CREATE TABLE retry_child (
                 parent_id INTEGER REFERENCES retry_parent(id)
                     DEFERRABLE INITIALLY DEFERRED
             );
             CREATE TRIGGER fail_reading_commit
             AFTER INSERT ON reading_state
             BEGIN INSERT INTO retry_child(parent_id) VALUES (404); END;",
        )
        .expect("install a deferred foreign-key failure for the first commit");

    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(profile.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(profile.path.clone(), notify));
    wait_for_outbox_state(&mut state, |state| {
        state.persistence_state == PersistenceState::Ready
    });

    assert!(state.set_reading_status("unknown-article", ReadingStatus::Saved));
    wait_for_outbox_state(&mut state, |state| {
        !state.reading_unknown_operation_ids.is_empty()
    });
    let operation_id = state
        .reading_unknown_operation_ids
        .iter()
        .next()
        .expect("unknown operation ID is visible")
        .clone();
    assert!(
        state.reading_pending_updates[&(reading_scope(), "unknown-article".to_owned())]
            .durably_queued
    );

    Connection::open(&profile.path)
        .expect("open main database to restore normal writes")
        .execute_batch("DROP TRIGGER fail_reading_commit;")
        .expect("remove only the synthetic failure trigger");
    assert!(state.retry_unknown_reading_writes());
    wait_for_outbox_state(&mut state, |state| {
        state.reading_unknown_operation_ids.is_empty()
            && state.reading_pending_updates.is_empty()
            && state.reading_status("unknown-article") == ReadingStatus::Saved
    });

    state.rollover_persistence_session();
    wait_for_outbox_state(&mut state, State::persistence_workers_quiesced);
    drop(state);

    let persisted = ReadingPersistence::open_for_profile(&profile.path, &reading_scope())
        .expect("reopen after the original operation was retried");
    assert!(
        persisted
            .hydrate_with_pending(&reading_scope())
            .expect("verify the original operation was ACKed")
            .pending
            .is_empty()
    );
    drop(persisted);
    let latest_operation_id: String = Connection::open(outbox_path(&profile.path))
        .expect("read the persisted Outbox revision")
        .query_row(
            "SELECT operation_id FROM outbox_revision WHERE article_key = 'unknown-article'",
            [],
            |row| row.get(0),
        )
        .expect("read the acknowledged original revision");
    assert_eq!(latest_operation_id, operation_id);
}

fn recover_unknown_after_replay(reconnect: bool) {
    let profile = TempProfile::new();
    drop(ReadingPersistence::open_for_profile(&profile.path, &reading_scope()).unwrap());
    let operation = {
        let mut outbox = ReadingOutbox::open_for_profile(&profile.path).unwrap();
        let admission = outbox
            .admit(
                &storage_scope(),
                "replay-unknown",
                StorageReadingStatus::Saved,
                301,
            )
            .unwrap();
        match admission {
            siftivra_storage::OutboxAdmission::DurablyQueued(operation) => operation,
            other => panic!("expected durable admission, got {other:?}"),
        }
    };
    let operation_id = operation.operation_id.to_string();
    Connection::open(&profile.path)
        .unwrap()
        .execute_batch(
            "CREATE TABLE retry_parent (id INTEGER PRIMARY KEY);
         CREATE TABLE retry_child (parent_id INTEGER REFERENCES retry_parent(id)
             DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER fail_reading_commit AFTER INSERT ON reading_state
         WHEN NEW.article_key = 'replay-unknown'
         BEGIN INSERT INTO retry_child(parent_id) VALUES (404); END;",
        )
        .unwrap();
    let main_lock = reconnect.then(|| {
        let connection = Connection::open(&profile.path).unwrap();
        connection.execute_batch("BEGIN IMMEDIATE").unwrap();
        connection
    });
    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(profile.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(profile.path.clone(), notify));
    if reconnect {
        wait_for_outbox_state(&mut state, |state| {
            state.persistence_state == PersistenceState::OutboxOnly
        });
        main_lock
            .as_ref()
            .unwrap()
            .execute_batch("ROLLBACK")
            .unwrap();
        assert!(state.set_reading_status("reconnect-trigger", ReadingStatus::Read));
    }
    wait_for_outbox_state(&mut state, |state| {
        state.reading_unknown_operation_ids.contains(&operation_id)
    });
    assert!(
        state
            .reading_outbox_pending
            .values()
            .any(|item| item.operation_id == operation_id)
    );
    Connection::open(&profile.path)
        .unwrap()
        .execute_batch("DROP TRIGGER fail_reading_commit;")
        .unwrap();
    assert!(state.retry_unknown_reading_writes());
    wait_for_outbox_state(&mut state, |state| {
        state.reading_unknown_operation_ids.is_empty()
            && state.reading_outbox_pending.is_empty()
            && state.reading_pending_updates.is_empty()
            && state.reading_status("replay-unknown") == ReadingStatus::Saved
    });
    state.rollover_persistence_session();
    wait_for_outbox_state(&mut state, State::persistence_workers_quiesced);
    let stored: String = Connection::open(outbox_path(&profile.path))
        .unwrap()
        .query_row(
            "SELECT operation_id FROM outbox_revision WHERE article_key = 'replay-unknown'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored, operation_id);
}

#[test]
fn startup_replay_unknown_retries_the_original_operation() {
    recover_unknown_after_replay(false);
}

#[test]
fn reconnect_replay_unknown_retries_the_original_operation() {
    recover_unknown_after_replay(true);
}

#[test]
fn locked_main_and_outbox_reject_persistence_without_claiming_a_durable_write() {
    let profile = TempProfile::new();
    drop(ReadingPersistence::open_for_profile(&profile.path, &reading_scope()).unwrap());
    let outbox = ReadingOutbox::open_for_profile(&profile.path).unwrap();
    let main = Connection::open(&profile.path).unwrap();
    main.execute_batch("BEGIN IMMEDIATE").unwrap();
    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(profile.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(profile.path.clone(), notify));
    assert!(state.set_reading_status("not-durable", ReadingStatus::Saved));
    wait_for_outbox_state(&mut state, |state| {
        state.persistence_state == PersistenceState::Unavailable
            && state.persistence_workers_quiesced()
    });
    assert!(state.reading_persistence_error.is_some());
    assert!(
        !state.reading_pending_updates[&(reading_scope(), "not-durable".to_owned())].durably_queued
    );
    main.execute_batch("ROLLBACK").unwrap();
    drop(main);
    assert!(outbox.pending().unwrap().is_empty());
    drop(outbox);
    let persisted = ReadingPersistence::open_for_profile(&profile.path, &reading_scope()).unwrap();
    assert_eq!(
        persisted.status("not-durable").unwrap(),
        ReadingStatus::Unread
    );
}

#[test]
fn full_outbox_rejects_a_new_key_and_restores_the_previous_reading_state() {
    let profile = TempProfile::new();
    {
        let mut storage = siftivra_storage::Storage::open(&profile.path).unwrap();
        storage
            .set_reading_state(
                &storage_scope(),
                "existing",
                StorageReadingStatus::Saved,
                100,
            )
            .unwrap();
    }
    drop(ReadingPersistence::open_for_profile(&profile.path, &reading_scope()).unwrap());
    {
        let mut outbox = ReadingOutbox::open_for_profile(&profile.path).unwrap();
        for index in 0..256 {
            outbox
                .admit(
                    &storage_scope(),
                    &format!("full-{index}"),
                    StorageReadingStatus::Read,
                    101,
                )
                .unwrap();
        }
    }
    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(profile.path.clone()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(profile.path.clone(), notify));
    wait_for_outbox_state(&mut state, |state| {
        state.persistence_state == PersistenceState::Ready
    });
    assert_eq!(state.reading_status("existing"), ReadingStatus::Saved);
    assert!(state.set_reading_status("existing", ReadingStatus::Hidden));
    wait_for_outbox_state(&mut state, |state| {
        state.reading_persistence_error.is_some()
    });
    assert_eq!(state.persistence_state, PersistenceState::Ready);
    assert_eq!(state.reading_status("existing"), ReadingStatus::Saved);
    assert!(state.reading_pending_updates.is_empty());
    assert!(state.set_reading_status("full-0", ReadingStatus::Hidden));
    wait_for_outbox_state(&mut state, |state| state.reading_pending_updates.is_empty());
    assert_eq!(state.reading_status("full-0"), ReadingStatus::Hidden);
    assert_eq!(state.persistence_state, PersistenceState::Ready);
    state.rollover_persistence_session();
    wait_for_outbox_state(&mut state, State::persistence_workers_quiesced);
}
