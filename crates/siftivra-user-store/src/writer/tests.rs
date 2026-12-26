//! Deterministic lifecycle checks using isolated SQLite profiles and worker gates.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use uuid::Uuid;

use super::{
    ReadingProfile, ReadingWriter, ReadingWriterError, ReadingWriterEvent, ReadingWriterReap,
    ReadingWriterResult, Registry, reap_deferred_in,
};
use crate::{
    ReadingCommand, ReadingOutcome, ReadingReceipt, ReadingScope, ReadingState, ReadingStoreError,
};

static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);
const WAIT: Duration = Duration::from_secs(5);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        loop {
            let number = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "siftivra-reading-writer-test-{}-{number}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create isolated test directory: {error}"),
            }
        }
    }

    fn profile(&self) -> PathBuf {
        self.0.join("profile")
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scope(node: &str) -> ReadingScope {
    ReadingScope::new(
        "https://service.example/api",
        node,
        "account",
        "profile",
        "source",
    )
    .unwrap()
}

fn article() -> CanonicalArticleUrl {
    CanonicalArticleUrl::parse("https://articles.example/reading").unwrap()
}

fn command(id: u128, node: &str, revision: u64, decision: ReadingDecision) -> ReadingCommand {
    ReadingCommand::new(
        Uuid::from_u128(id),
        scope(node),
        article(),
        revision,
        decision,
    )
    .unwrap()
}

fn receipt(id: u128, revision: u64) -> ReadingReceipt {
    ReadingReceipt {
        operation_id: Uuid::from_u128(id),
        revision,
    }
}

fn spawn(
    profile: ReadingProfile,
    registry: Arc<Registry>,
    hook: Option<Arc<dyn Fn() + Send + Sync>>,
) -> (ReadingWriter, mpsc::Receiver<()>) {
    let (wake, wakes) = mpsc::channel();
    let writer = ReadingWriter::spawn_in(
        profile,
        Arc::new(move || {
            let _ = wake.send(());
        }),
        registry,
        hook,
    )
    .unwrap();
    (writer, wakes)
}

fn event(writer: &ReadingWriter, wakes: &mpsc::Receiver<()>) -> ReadingWriterEvent {
    let deadline = Instant::now() + WAIT;
    loop {
        if let Some(event) = writer.try_event() {
            return event;
        }
        wakes
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("worker did not publish an event");
    }
}

fn ready(writer: &ReadingWriter, wakes: &mpsc::Receiver<()>) {
    assert!(matches!(event(writer, wakes), ReadingWriterEvent::Ready));
}

fn finished(
    writer: &ReadingWriter,
    wakes: &mpsc::Receiver<()>,
    expected: super::ReadingTaskId,
) -> ReadingWriterResult {
    match event(writer, wakes) {
        ReadingWriterEvent::Finished { task_id, result } => {
            assert_eq!(task_id, expected);
            result
        }
        _ => panic!("expected operation result"),
    }
}

fn registry() -> Arc<Registry> {
    Arc::new(Registry::default())
}

#[test]
fn lane_preserves_terminal_results_and_scoped_receipts() {
    let directory = TestDirectory::new();
    let registry = registry();
    let (mut writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry.clone(),
        None,
    );
    ready(&writer, &wakes);
    let worker_id = writer.task_id();
    let operation = command(1, "node-a", 0, ReadingDecision::Saved(Some(10)));
    let apply_id = writer.try_apply(&operation).unwrap();
    assert!(matches!(
        writer.try_load(scope("node-b"), article()),
        Err(ReadingWriterError::Busy)
    ));
    assert!(matches!(
        finished(&writer, &wakes, apply_id),
        ReadingWriterResult::Applied(Ok(ReadingOutcome::Committed(value))) if value == receipt(1, 1)
    ));

    let load_id = writer.try_load(scope("node-a"), article()).unwrap();
    assert!(load_id.get() > apply_id.get());
    assert!(matches!(
        finished(&writer, &wakes, load_id),
        ReadingWriterResult::Loaded(Ok(state))
            if state.revision == 1 && state.decisions.saved_at_ms == Some(10)
    ));
    let other_id = writer.try_load(scope("node-b"), article()).unwrap();
    assert!(other_id.get() > load_id.get());
    assert!(matches!(
        finished(&writer, &wakes, other_id),
        ReadingWriterResult::Loaded(Ok(state)) if state == ReadingState::default()
    ));
    let receipt_id = writer.try_receipt(&operation).unwrap();
    assert!(receipt_id.get() > other_id.get());
    assert!(matches!(
        finished(&writer, &wakes, receipt_id),
        ReadingWriterResult::Receipt(Ok(Some(value))) if value == receipt(1, 1)
    ));
    assert_eq!(writer.task_id(), worker_id);
    writer.close();
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));

    let (mut reopened, wakes) = spawn(ReadingProfile::Open(directory.profile()), registry, None);
    ready(&reopened, &wakes);
    assert!(reopened.task_id().get() > worker_id.get());
    let retry_id = reopened.try_apply(&operation).unwrap();
    assert!(matches!(
        finished(&reopened, &wakes, retry_id),
        ReadingWriterResult::Applied(Ok(ReadingOutcome::Replayed(value))) if value == receipt(1, 1)
    ));
    reopened.close();
    assert!(matches!(
        reopened.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));
}

#[test]
fn startup_failure_is_reported_without_creating_a_profile() {
    let directory = TestDirectory::new();
    let (mut writer, wakes) = spawn(ReadingProfile::Open(directory.profile()), registry(), None);
    assert!(matches!(
        event(&writer, &wakes),
        ReadingWriterEvent::StartupFailed(ReadingStoreError::Io)
    ));
    assert!(!directory.profile().exists());
    writer.close();
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));
}

#[test]
fn startup_failure_can_retry_on_the_same_owned_worker() {
    let directory = TestDirectory::new();
    let (mut writer, wakes) = spawn(ReadingProfile::Open(directory.profile()), registry(), None);
    assert_eq!(
        event(&writer, &wakes),
        ReadingWriterEvent::StartupFailed(ReadingStoreError::Io)
    );
    let id = writer.try_retry_profile().unwrap();
    assert_eq!(
        finished(&writer, &wakes, id),
        ReadingWriterResult::ProfileOpened(Err(ReadingStoreError::Io))
    );
    assert!(!directory.profile().exists());
    drop(crate::ReadingStore::create(directory.profile()).unwrap());
    let id = writer.try_retry_profile().unwrap();
    assert_eq!(
        finished(&writer, &wakes, id),
        ReadingWriterResult::ProfileOpened(Ok(()))
    );
    let load = writer.try_load(scope("a"), article()).unwrap();
    assert!(matches!(
        finished(&writer, &wakes, load),
        ReadingWriterResult::Loaded(Ok(_))
    ));
    writer.close();
    assert_eq!(writer.try_retry_profile(), Err(ReadingWriterError::Closed));
    assert_eq!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
}

#[test]
fn later_list_is_recovered_by_the_bounded_writer() {
    use crate::ReadingListKind;

    let directory = TestDirectory::new();
    let registry = registry();
    let (mut writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry.clone(),
        None,
    );
    ready(&writer, &wakes);
    let operation = command(11, "a", 0, ReadingDecision::Later(Some(10)));
    let apply = writer.try_apply(&operation).unwrap();
    assert!(matches!(
        finished(&writer, &wakes, apply),
        ReadingWriterResult::Applied(Ok(ReadingOutcome::Committed(_)))
    ));
    writer.close();
    assert_eq!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
    drop(writer);

    let (mut reopened, wakes) = spawn(ReadingProfile::Open(directory.profile()), registry, None);
    ready(&reopened, &wakes);
    let list = reopened
        .try_list(scope("a"), ReadingListKind::Later, None, 10)
        .unwrap();
    let ReadingWriterResult::Listed(Ok(page)) = finished(&reopened, &wakes, list) else {
        panic!("expected the accepted list operation");
    };
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].state.decisions.later_at_ms, Some(10));
    assert_eq!(page.entries[0].state.decisions.saved_at_ms, None);
    reopened.close();
    assert_eq!(
        reopened.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
}

#[test]
fn missing_profile_requires_explicit_creation_and_lists_after_reopen() {
    use crate::ReadingListKind;

    let directory = TestDirectory::new();
    let registry = registry();
    let (mut writer, wakes) = spawn(
        ReadingProfile::OpenIfExists(directory.profile()),
        registry.clone(),
        None,
    );
    assert_eq!(event(&writer, &wakes), ReadingWriterEvent::ProfileMissing);
    assert!(!directory.profile().exists());
    assert!(matches!(
        writer.try_load(scope("a"), article()),
        Err(ReadingWriterError::Starting)
    ));
    let create = writer.try_create_profile().unwrap();
    assert_eq!(
        finished(&writer, &wakes, create),
        ReadingWriterResult::ProfileOpened(Ok(()))
    );
    let operation = command(11, "a", 0, ReadingDecision::Saved(Some(10)));
    let apply = writer.try_apply(&operation).unwrap();
    assert!(matches!(
        finished(&writer, &wakes, apply),
        ReadingWriterResult::Applied(Ok(ReadingOutcome::Committed(_)))
    ));
    writer.close();
    assert_eq!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
    drop(writer);

    let (mut reopened, wakes) = spawn(
        ReadingProfile::OpenIfExists(directory.profile()),
        registry,
        None,
    );
    ready(&reopened, &wakes);
    let list = reopened
        .try_list(scope("a"), ReadingListKind::Saved, None, 10)
        .unwrap();
    reopened.close();
    let ReadingWriterResult::Listed(Ok(page)) = finished(&reopened, &wakes, list) else {
        panic!("expected the accepted list operation to drain");
    };
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].state.decisions.saved_at_ms, Some(10));
    assert_eq!(
        reopened.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    );
}

fn gate() -> (
    Arc<dyn Fn() + Send + Sync>,
    mpsc::Receiver<()>,
    mpsc::Sender<()>,
) {
    let (entered, entries) = mpsc::channel();
    let (release, releases) = mpsc::channel();
    let releases = Mutex::new(releases);
    let hook = Arc::new(move || {
        let _ = entered.send(());
        // Dropping the sender also releases the worker if the test fails.
        let _ = releases.lock().unwrap().recv();
    });
    (hook, entries, release)
}

#[test]
fn closing_drains_accepted_write_and_timeout_keeps_the_worker() {
    let directory = TestDirectory::new();
    let (hook, entered, release) = gate();
    let (mut writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry(),
        Some(hook),
    );
    ready(&writer, &wakes);
    let operation = command(2, "node-a", 0, ReadingDecision::Hidden(Some(20)));
    let id = writer.try_apply(&operation).unwrap();
    entered.recv_timeout(WAIT).unwrap();
    writer.close();
    assert!(matches!(
        writer.try_apply(&operation),
        Err(ReadingWriterError::Closed)
    ));
    assert!(matches!(
        writer.reap_until(Instant::now()),
        ReadingWriterReap::TimedOut
    ));
    writer.close();
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::TimedOut
    ));
    release.send(()).unwrap();
    assert!(matches!(
        finished(&writer, &wakes, id),
        ReadingWriterResult::Applied(Ok(ReadingOutcome::Committed(value))) if value == receipt(2, 1)
    ));
    // A timed-out shutdown still owns the join handle.
    let deadline = Instant::now() + WAIT;
    loop {
        match writer.reap_until(deadline) {
            ReadingWriterReap::Reaped => break,
            ReadingWriterReap::TimedOut if Instant::now() < deadline => {
                std::thread::yield_now();
            }
            _ => panic!("worker was not joined after release"),
        }
    }
    let store = crate::ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(store.receipt(&operation).unwrap(), Some(receipt(2, 1)));
    assert_eq!(
        store
            .load(&scope("node-a"), &article())
            .unwrap()
            .decisions
            .hidden_at_ms,
        Some(20)
    );
}

#[test]
fn dropped_owner_preserves_accepted_result_until_deferred_join() {
    let directory = TestDirectory::new();
    let registry = registry();
    let (hook, entered, release) = gate();
    let (writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry.clone(),
        Some(hook),
    );
    ready(&writer, &wakes);
    let operation = command(3, "node-a", 0, ReadingDecision::Read(Some(30)));
    let writer_id = writer.task_id();
    let id = writer.try_apply(&operation).unwrap();
    entered.recv_timeout(WAIT).unwrap();
    drop(writer);
    let timed_out = reap_deferred_in(&registry, Instant::now()).unwrap();
    assert_eq!(timed_out.task_id, writer_id);
    assert!(matches!(timed_out.outcome, ReadingWriterReap::TimedOut));
    release.send(()).unwrap();
    wakes.recv_timeout(WAIT).unwrap();
    let deadline = Instant::now() + WAIT;
    loop {
        let report = reap_deferred_in(&registry, deadline).expect("deferred owner disappeared");
        match report.outcome {
            ReadingWriterReap::Reaped => {
                assert!(matches!(
                    report.event,
                    Some(ReadingWriterEvent::Finished {
                        task_id,
                        result: ReadingWriterResult::Applied(Ok(ReadingOutcome::Committed(value)))
                    }) if task_id == id && value == receipt(3, 1)
                ));
                break;
            }
            ReadingWriterReap::TimedOut if Instant::now() < deadline => {
                std::thread::yield_now();
            }
            _ => panic!("deferred worker was not joined"),
        }
    }
    assert!(reap_deferred_in(&registry, Instant::now()).is_none());
    let store = crate::ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(store.receipt(&operation).unwrap(), Some(receipt(3, 1)));
}

#[test]
fn busy_write_is_reported_and_the_same_operation_can_be_retried() {
    let directory = TestDirectory::new();
    let (mut writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry(),
        None,
    );
    ready(&writer, &wakes);
    let blocker =
        rusqlite::Connection::open(directory.profile().join(crate::READING_DB_FILE)).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    let operation = command(4, "node-a", 0, ReadingDecision::Later(Some(40)));
    let id = writer.try_apply(&operation).unwrap();
    assert!(matches!(
        finished(&writer, &wakes, id),
        ReadingWriterResult::Applied(Err(ReadingStoreError::Busy))
    ));
    blocker.execute_batch("ROLLBACK").unwrap();
    let retry = writer.try_apply(&operation).unwrap();
    assert!(retry.get() > id.get());
    assert!(matches!(
        finished(&writer, &wakes, retry),
        ReadingWriterResult::Applied(Ok(ReadingOutcome::Committed(value))) if value == receipt(4, 1)
    ));
    writer.close();
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));
    drop(blocker);
    let store = crate::ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(store.receipt(&operation).unwrap(), Some(receipt(4, 1)));
}

#[test]
fn panic_reports_the_active_operation_and_is_joined() {
    let directory = TestDirectory::new();
    let hook = Arc::new(|| panic!("synthetic worker failure"));
    let (mut writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry(),
        Some(hook),
    );
    ready(&writer, &wakes);
    let operation = command(5, "node-a", 0, ReadingDecision::Saved(Some(50)));
    let id = writer.try_apply(&operation).unwrap();
    assert!(matches!(
        event(&writer, &wakes),
        ReadingWriterEvent::Panicked { task_id: Some(value) } if value == id
    ));
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Panicked
    ));
    let store = crate::ReadingStore::open(directory.profile()).unwrap();
    assert_eq!(store.receipt(&operation).unwrap(), None);
}

#[test]
fn registry_rejects_another_worker_until_the_first_is_reaped() {
    let directory = TestDirectory::new();
    let registry = registry();
    let (mut writer, wakes) = spawn(
        ReadingProfile::Create(directory.profile()),
        registry.clone(),
        None,
    );
    ready(&writer, &wakes);
    assert!(matches!(
        ReadingWriter::spawn_in(
            ReadingProfile::Open(directory.profile()),
            Arc::new(|| {}),
            registry.clone(),
            None
        ),
        Err(ReadingWriterError::Capacity)
    ));
    writer.close();
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));
    let (mut reopened, wakes) = spawn(ReadingProfile::Open(directory.profile()), registry, None);
    ready(&reopened, &wakes);
    reopened.close();
    assert!(matches!(
        reopened.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));
}

#[test]
fn public_spawn_uses_one_application_wide_slot() {
    let directory = TestDirectory::new();
    let (wake, wakes) = mpsc::channel();
    let mut writer = ReadingWriter::spawn(ReadingProfile::Create(directory.profile()), move || {
        let _ = wake.send(());
    })
    .unwrap();
    ready(&writer, &wakes);
    assert!(matches!(
        ReadingWriter::spawn(ReadingProfile::Open(directory.profile()), || {}),
        Err(ReadingWriterError::Capacity)
    ));
    writer.close();
    assert!(matches!(
        writer.reap_until(Instant::now() + WAIT),
        ReadingWriterReap::Reaped
    ));
}
