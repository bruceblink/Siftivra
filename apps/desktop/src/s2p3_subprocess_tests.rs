//! Cross-process recovery probes using isolated profiles and the product worker.

#![cfg(unix)]

use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use rune::{AppSpec, Env, QuitCleanupStatus, QuitReason, QuitResponse};
use siftivra_core::reading::{ReadingScope, ReadingStatus};
use siftivra_storage::{
    OutboxAdmission, ReadingApplyOutcome, ReadingOutbox, ReadingOutboxOperation, Storage,
    StorageScope,
};

use crate::reading_persistence_worker::{self, Event};
use crate::state::{PersistenceState, State, on_quit_cleanup, on_quit_request_with_reason};

const PROBE: &str = "SIFTIVRA_S2P3_PROBE";
const PROFILE: &str = "SIFTIVRA_S2P3_PROFILE";
const CHECKPOINT: &str = "SIFTIVRA_S2P3_CHECKPOINT";
const TIMEOUT: Duration = Duration::from_secs(30);

fn scope() -> ReadingScope {
    ReadingScope::new("desktop", "local", "default").unwrap()
}

fn storage_scope() -> StorageScope {
    StorageScope::new("desktop", "v1", "local", "default", "reading").unwrap()
}

struct Profile(PathBuf);

impl Profile {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "siftivra-s2p3-{}-{}",
            std::process::id(),
            uuid_suffix()
        ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let profile = Self(dir);
        drop(Storage::open_with_outbox(profile.database()).unwrap());
        profile
    }

    fn database(&self) -> PathBuf {
        self.0.join("profile.sqlite")
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn uuid_suffix() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos()
        .to_string()
}

struct ProbeChild(Child, Option<std::thread::JoinHandle<()>>);

impl ProbeChild {
    fn start(mode: &str, path: &Path) -> Self {
        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "s2p3_subprocess_tests::child_probe",
                "--nocapture",
            ])
            .env(PROBE, mode)
            .env(PROFILE, path)
            .stdin(Stdio::piped())
            .stdout(if matches!(mode, "queued" | "applied") {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        Self(child, None)
    }

    fn checkpoint(&mut self) {
        let stdout = self.0.stdout.take().unwrap();
        let (sender, receiver) = mpsc::channel();
        self.1 = Some(std::thread::spawn(move || {
            let mut sender = Some(sender);
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.contains(CHECKPOINT)
                    && let Some(sender) = sender.take()
                {
                    let _ = sender.send(());
                }
            }
        }));
        receiver
            .recv_timeout(TIMEOUT)
            .expect("child reached durable checkpoint");
    }

    fn kill_at_checkpoint(&mut self) {
        self.checkpoint();
        self.0.kill().unwrap();
        assert_eq!(self.0.wait().unwrap().signal(), Some(9));
        self.join_reader();
    }

    fn join_reader(&mut self) {
        if let Some(reader) = self.1.take() {
            reader.join().expect("checkpoint reader terminated");
        }
    }
}

impl Drop for ProbeChild {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
        if let Some(reader) = self.1.take() {
            let _ = reader.join();
        }
    }
}

fn hold_checkpoint() {
    println!("{CHECKPOINT}");
    std::io::stdout().flush().unwrap();
    // The parent terminates this specific child after observing the checkpoint.
    let mut byte = [0];
    std::io::stdin()
        .read_exact(&mut byte)
        .expect("parent kept probe alive");
}

fn headless_recover(path: &Path, write: bool) {
    let notify: reading_persistence_worker::Notify = Arc::new(|| {});
    let mut state = State {
        persistence_path: Some(path.to_owned()),
        persistence_notify: Some(Arc::clone(&notify)),
        ..State::default()
    };
    assert!(state.start_persistence_workers(path.to_owned(), notify));
    let mut runtime = AppSpec::new("Recovery probe", (120.0, 80.0), State::default, |_, _| {
        rune::el()
    })
    .with_state(state)
    .on_quit_request_with_reason(on_quit_request_with_reason)
    .on_quit_cleanup(Duration::from_secs(2), on_quit_cleanup)
    .headless_runtime((120.0, 80.0), Env::default());
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let mut ready = false;
        runtime.update(|state, _| {
            state.poll_reading_persistence();
            state.poll_history_persistence();
            ready = state.persistence_state == PersistenceState::Ready;
            if ready && !write {
                assert_eq!(state.reading_status("article"), ReadingStatus::Saved);
            }
        });
        if ready {
            break;
        }
        assert!(Instant::now() < deadline, "recovery did not become ready");
        std::thread::yield_now();
    }
    if write {
        runtime
            .update(|state, _| assert!(state.set_reading_status("article", ReadingStatus::Saved)));
        loop {
            let mut applied = false;
            runtime.update(|state, _| {
                state.poll_reading_persistence();
                applied = state.reading_pending_updates.is_empty();
            });
            if applied {
                break;
            }
            assert!(Instant::now() < deadline, "write did not complete");
            std::thread::yield_now();
        }
    }
    assert_eq!(runtime.request_quit(QuitReason::User), QuitResponse::Quit);
    while runtime.quit_cleanup_status() != QuitCleanupStatus::Completed {
        assert!(Instant::now() < deadline, "cleanup did not finish");
        runtime.frame(0.0);
        std::thread::yield_now();
    }
}

#[test]
fn child_probe() {
    let Some(mode) = std::env::var_os(PROBE) else {
        return;
    };
    let path = PathBuf::from(std::env::var_os(PROFILE).unwrap());
    match mode.to_str().unwrap() {
        "queued" => {
            let (sender, receiver) = mpsc::channel();
            let worker = reading_persistence_worker::spawn(
                path,
                scope(),
                Arc::new(move || {
                    let _ = sender.send(());
                }),
                1,
            );
            let deadline = Instant::now() + TIMEOUT;
            let mut submitted = false;
            loop {
                while let Some(event) = worker.try_event() {
                    match event.event {
                        Event::OutboxOnly { .. } if !submitted => {
                            worker
                                .try_set(scope(), "article".into(), ReadingStatus::Saved, 100, 1)
                                .unwrap();
                            submitted = true;
                        }
                        Event::WriteQueued { .. } => {
                            hold_checkpoint();
                            return;
                        }
                        Event::Error(error) | Event::WriteFailed { error, .. } => {
                            panic!("worker failed: {error}")
                        }
                        _ => {}
                    }
                }
                receiver
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .expect("worker progress");
            }
        }
        "applied" => {
            let (mut storage, mut outbox) = Storage::open_with_outbox(&path).unwrap();
            let OutboxAdmission::DurablyQueued(operation) = outbox
                .admit(
                    &storage_scope(),
                    "article",
                    siftivra_storage::ReadingStatus::Saved,
                    100,
                )
                .unwrap()
            else {
                panic!("admission failed")
            };
            assert_eq!(
                storage.apply_outbox_operation(&operation).unwrap(),
                ReadingApplyOutcome::Applied
            );
            hold_checkpoint();
        }
        "recover" => headless_recover(&path, false),
        "normal" => headless_recover(&path, true),
        "failed" | "blocked" => {
            let (sender, receiver) = mpsc::channel();
            let worker = reading_persistence_worker::spawn(
                path,
                scope(),
                Arc::new(move || {
                    let _ = sender.send(());
                }),
                1,
            );
            let deadline = Instant::now() + TIMEOUT;
            let mut submitted = false;
            loop {
                while let Some(event) = worker.try_event() {
                    match event.event {
                        Event::Ready if mode == "failed" && !submitted => {
                            worker
                                .try_set(scope(), "article".into(), ReadingStatus::Saved, 100, 1)
                                .unwrap();
                            submitted = true;
                        }
                        Event::WriteFailed { .. } if mode == "failed" => {
                            let watch = worker.shutdown_watch().unwrap();
                            assert!(crate::persistence_lifecycle::wait_for_joins(
                                &[watch],
                                deadline
                            ));
                            return;
                        }
                        Event::Error(_) if mode == "blocked" => {
                            let watch = worker.shutdown_watch().unwrap();
                            assert!(crate::persistence_lifecycle::wait_for_joins(
                                &[watch],
                                deadline
                            ));
                            return;
                        }
                        Event::WriteQueued { .. } | Event::Error(_) | Event::WriteFailed { .. } => {
                            panic!("unexpected worker result")
                        }
                        _ => {}
                    }
                }
                receiver
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .expect("worker progress");
            }
        }
        _ => panic!("unknown probe"),
    }
}

#[test]
fn queued_while_main_missing_survives_sigkill_and_rune_recovery() {
    let profile = Profile::new();
    let main = profile.database();
    seed_other_node(&main);
    let saved_main = profile.0.join("saved.sqlite");
    fs::rename(&main, &saved_main).unwrap();
    ProbeChild::start("queued", &main).kill_at_checkpoint();
    assert!(!main.exists());
    let outbox = ReadingOutbox::open_for_profile(&main).unwrap();
    let pending = outbox.pending().unwrap();
    assert_eq!(pending.len(), 1);
    drop(outbox);
    fs::rename(saved_main, &main).unwrap();
    recover_and_check(&main);
    verify_replayed(&main, &pending[0]);
    eprintln!("S2P3 queued-sigkill-recovery PASS");
}

#[test]
fn committed_main_without_ack_replays_idempotently_after_sigkill() {
    let profile = Profile::new();
    let main = profile.database();
    seed_other_node(&main);
    ProbeChild::start("applied", &main).kill_at_checkpoint();
    let (mut storage, outbox) = Storage::open_with_outbox(&main).unwrap();
    let operation = outbox.pending().unwrap().pop().unwrap();
    assert_eq!(
        storage.apply_outbox_operation(&operation).unwrap(),
        ReadingApplyOutcome::AlreadyApplied
    );
    drop(outbox);
    drop(storage);
    recover_and_check(&main);
    verify_replayed(&main, &operation);
    eprintln!("S2P3 applied-before-ack-sigkill-replay PASS");
}

fn other_scope() -> StorageScope {
    StorageScope::new("other-node", "v1", "local", "default", "reading").unwrap()
}

fn seed_other_node(main: &Path) {
    let (mut storage, mut outbox) = Storage::open_with_outbox(main).unwrap();
    let OutboxAdmission::DurablyQueued(operation) = outbox
        .admit(
            &other_scope(),
            "article",
            siftivra_storage::ReadingStatus::Hidden,
            90,
        )
        .unwrap()
    else {
        panic!("seed admission failed")
    };
    assert_eq!(
        storage.apply_outbox_operation(&operation).unwrap(),
        ReadingApplyOutcome::Applied
    );
    storage
        .acknowledge_outbox_operation(&mut outbox, &operation)
        .unwrap();
    assert_eq!(
        storage
            .get_reading_state(&other_scope(), "article")
            .unwrap(),
        siftivra_storage::ReadingStatus::Hidden
    );
}

fn verify_replayed(main: &Path, operation: &ReadingOutboxOperation) {
    let (storage, outbox) = Storage::open_with_outbox(main).unwrap();
    assert!(outbox.pending().unwrap().is_empty());
    assert_eq!(
        storage
            .get_reading_state(&other_scope(), "article")
            .unwrap(),
        siftivra_storage::ReadingStatus::Hidden
    );
    drop(outbox);
    drop(storage);
    check_database(main);
    let mut sidecar = main.as_os_str().to_owned();
    sidecar.push(".reading-outbox.sqlite");
    check_database(Path::new(&sidecar));
    let connection =
        rusqlite::Connection::open_with_flags(main, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let count: i64 = connection
        .query_row(
            "SELECT COUNT(*) FROM reading_operation_receipt r JOIN reading_state_revision v
         ON r.operation_id = v.operation_id AND r.envelope = v.envelope
         WHERE r.operation_id = ?1 AND v.revision = ?2 AND r.node_scope = ?3
           AND r.account_scope = ?4 AND r.profile = ?5 AND r.article_key = ?6
           AND v.node_scope = r.node_scope AND v.account_scope = r.account_scope
           AND v.profile = r.profile AND v.article_key = r.article_key",
            rusqlite::params![
                operation.operation_id.to_string(),
                operation.revision,
                operation.scope.node_scope(),
                operation.scope.account_scope(),
                operation.scope.profile(),
                operation.article_key
            ],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        count, 1,
        "original operation must have one matching receipt and revision"
    );
    let scope_receipts: i64 = connection.query_row(
        "SELECT COUNT(*) FROM reading_operation_receipt WHERE node_scope = ?1 AND account_scope = ?2 AND profile = ?3 AND article_key = ?4",
        rusqlite::params![operation.scope.node_scope(), operation.scope.account_scope(), operation.scope.profile(), operation.article_key],
        |row| row.get(0),
    ).unwrap();
    assert_eq!(scope_receipts, 1);
}

fn check_database(path: &Path) {
    let connection =
        rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .unwrap();
    let result: String = connection
        .query_row("PRAGMA quick_check", [], |row| row.get(0))
        .unwrap();
    assert_eq!(result, "ok");
}

fn recover_and_check(main: &Path) {
    run_child("recover", main);
    let (storage, outbox) = Storage::open_with_outbox(main).unwrap();
    assert!(outbox.pending().unwrap().is_empty());
    assert_eq!(
        storage
            .get_reading_state(&storage_scope(), "article")
            .unwrap(),
        siftivra_storage::ReadingStatus::Saved
    );
}

fn run_child(mode: &str, main: &Path) {
    let mut child = ProbeChild::start(mode, main);
    let deadline = Instant::now() + TIMEOUT;
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success(), "recovery process failed: {status}");
            break;
        }
        assert!(Instant::now() < deadline, "recovery process timed out");
        std::thread::yield_now();
    }
}

#[test]
fn normal_exit_persists_reading_state() {
    let profile = Profile::new();
    run_child("normal", &profile.database());
    recover_and_check(&profile.database());
    eprintln!("S2P3 normal-exit-reopen PASS");
}

#[test]
fn blocked_main_path_and_failed_outbox_write_preserve_existing_pair() {
    let profile = Profile::new();
    let main = profile.database();
    let saved_main = profile.0.join("saved.sqlite");
    fs::rename(&main, &saved_main).unwrap();
    fs::create_dir(&main).unwrap();
    run_child("blocked", &main);
    fs::remove_dir(&main).unwrap();
    fs::rename(saved_main, &main).unwrap();
    let mut sidecar = main.as_os_str().to_owned();
    sidecar.push(".reading-outbox.sqlite");
    let connection = rusqlite::Connection::open(PathBuf::from(sidecar)).unwrap();
    connection.execute_batch("CREATE TRIGGER synthetic_write_failure BEFORE INSERT ON outbox_pending BEGIN SELECT RAISE(ABORT, 'synthetic write failure'); END;").unwrap();
    drop(connection);
    run_child("failed", &main);
    let (storage, outbox) = Storage::open_with_outbox(&main).unwrap();
    assert!(outbox.pending().unwrap().is_empty());
    assert_eq!(
        storage
            .get_reading_state(&storage_scope(), "article")
            .unwrap(),
        siftivra_storage::ReadingStatus::Unread
    );
    eprintln!("S2P3 blocked-main-and-failed-admission PASS");
}
