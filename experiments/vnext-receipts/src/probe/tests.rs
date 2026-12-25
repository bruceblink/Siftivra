use super::*;
use std::{
    fs,
    process::{Child, Command as ProcessCommand, Stdio},
    thread,
    time::Instant,
};
use tempfile::TempDir;

fn scope(n: u128) -> Scope {
    Scope {
        endpoint: Uuid::from_u128(101),
        node: Uuid::from_u128(102),
        account: Uuid::from_u128(n),
        profile: Uuid::from_u128(104),
        namespace: Uuid::from_u128(105),
    }
}

fn article(suffix: &str) -> CanonicalArticleUrl {
    CanonicalArticleUrl::parse(&format!("https://fixture.example/{suffix}")).unwrap()
}

fn command(
    id: u128,
    scope: Scope,
    url: CanonicalArticleUrl,
    revision: u64,
    decision: ReadingDecision,
) -> Command {
    Command {
        operation_id: Uuid::from_u128(id),
        scope,
        article: url,
        expected_revision: revision,
        decision,
    }
}

fn fixture() -> (TempDir, std::path::PathBuf, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("experimental-user.sqlite");
    let store = Store::create(&path).unwrap();
    (dir, path, store)
}

fn receipt(command: &Command) -> Receipt {
    Receipt {
        operation_id: command.operation_id,
        revision: command.expected_revision + 1,
    }
}

#[test]
fn commits_independent_fields_and_receipts_then_recovers_after_reopen() {
    let (_dir, path, mut store) = fixture();
    let version: String = store
        .connection
        .query_row("SELECT sqlite_version()", [], |r| r.get(0))
        .unwrap();
    println!("bundled SQLite {version}");
    assert_eq!(
        store
            .connection
            .pragma_query_value(None, "journal_mode", |r| r.get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    assert_eq!(
        store
            .connection
            .pragma_query_value(None, "synchronous", |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
    assert_eq!(
        store
            .connection
            .pragma_query_value(None, "foreign_keys", |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
    let a = article("independent");
    let s = scope(1);
    let operations = [
        ReadingDecision::Read(Some(10)),
        ReadingDecision::Saved(Some(20)),
        ReadingDecision::Later(Some(30)),
        ReadingDecision::Hidden(Some(40)),
        ReadingDecision::Saved(None),
    ];
    for (n, decision) in operations.into_iter().enumerate() {
        let c = command(n as u128 + 1, s, a.clone(), n as u64, decision);
        assert_eq!(store.apply(&c), Ok(Outcome::Committed(receipt(&c))));
        assert_eq!(store.read_receipt(c.operation_id), Ok(Some(receipt(&c))));
    }
    drop(store);
    let store = Store::open_existing(&path).unwrap();
    assert_eq!(
        store.state(s, &a).unwrap(),
        State {
            revision: 5,
            decisions: ReaderDecisions {
                read_at_ms: Some(10),
                saved_at_ms: None,
                later_at_ms: Some(30),
                hidden_at_ms: Some(40)
            },
        }
    );
}

#[test]
fn replay_returns_original_receipt_without_overwriting_newer_state() {
    let (_dir, path, mut store) = fixture();
    let a = article("replay");
    let first = command(1, scope(1), a.clone(), 0, ReadingDecision::Read(Some(5)));
    let second = command(2, scope(1), a.clone(), 1, ReadingDecision::Read(None));
    assert_eq!(store.apply(&first), Ok(Outcome::Committed(receipt(&first))));
    assert_eq!(
        store.apply(&second),
        Ok(Outcome::Committed(receipt(&second)))
    );
    drop(store);
    let mut store = Store::open_existing(&path).unwrap();
    assert_eq!(store.apply(&first), Ok(Outcome::Replayed(receipt(&first))));
    assert_eq!(store.state(scope(1), &a).unwrap().revision, 2);
    assert_eq!(
        store.state(scope(1), &a).unwrap().decisions.read_at_ms,
        None
    );
    assert_eq!(
        store
            .connection
            .query_row("SELECT count(*) FROM receipts", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn conflicting_uuid_and_stale_revision_do_not_mutate_or_ack() {
    let (_dir, _, mut store) = fixture();
    let a = article("conflict");
    let original = command(1, scope(1), a.clone(), 0, ReadingDecision::Read(Some(5)));
    store.apply(&original).unwrap();
    for altered in [
        command(1, scope(1), a.clone(), 0, ReadingDecision::Read(Some(6))),
        command(1, scope(2), a.clone(), 0, ReadingDecision::Read(Some(5))),
        command(
            1,
            scope(1),
            article("different-url"),
            0,
            ReadingDecision::Read(Some(5)),
        ),
        command(1, scope(1), a.clone(), 1, ReadingDecision::Read(Some(5))),
        command(1, scope(1), a.clone(), 0, ReadingDecision::Saved(Some(5))),
    ] {
        assert_eq!(store.apply(&altered), Err(Failure::OperationConflict));
    }
    let stale = command(2, scope(1), a.clone(), 0, ReadingDecision::Read(None));
    assert_eq!(store.apply(&stale), Err(Failure::RevisionConflict));
    assert_eq!(store.read_receipt(stale.operation_id), Ok(None));
    assert_eq!(
        store.state(scope(1), &a).unwrap().decisions.read_at_ms,
        Some(5)
    );
    assert_eq!(store.state(scope(2), &a).unwrap(), State::default());
}

#[test]
fn all_five_scope_components_and_url_identity_are_isolated() {
    let (_dir, _, mut store) = fixture();
    let a = article("scope");
    let s = scope(1);
    let variants = [
        Scope {
            endpoint: Uuid::from_u128(201),
            ..s
        },
        Scope {
            node: Uuid::from_u128(202),
            ..s
        },
        Scope {
            account: Uuid::from_u128(203),
            ..s
        },
        Scope {
            profile: Uuid::from_u128(204),
            ..s
        },
        Scope {
            namespace: Uuid::from_u128(205),
            ..s
        },
    ];
    store
        .apply(&command(
            1,
            s,
            a.clone(),
            0,
            ReadingDecision::Saved(Some(7)),
        ))
        .unwrap();
    for (n, variant) in variants.into_iter().enumerate() {
        assert_eq!(store.state(variant, &a).unwrap(), State::default());
        store
            .apply(&command(
                n as u128 + 2,
                variant,
                a.clone(),
                0,
                ReadingDecision::Hidden(Some(8)),
            ))
            .unwrap();
        assert_eq!(
            store.state(variant, &a).unwrap().decisions.saved_at_ms,
            None
        );
    }
    assert_eq!(store.state(s, &a).unwrap().decisions.saved_at_ms, Some(7));
    assert_eq!(store.state(s, &a).unwrap().decisions.hidden_at_ms, None);
    assert_eq!(
        store.state(s, &article("scope?version=2")).unwrap(),
        State::default()
    );
    let equivalent = CanonicalArticleUrl::parse("https://FIXTURE.example:443/scope").unwrap();
    assert_eq!(
        store.state(s, &equivalent).unwrap(),
        store.state(s, &a).unwrap()
    );
}

#[test]
fn forced_digest_collision_fails_closed_before_receipt() {
    let (_dir, _, mut store) = fixture();
    let a = article("collision");
    let identity = a.identity();
    store
        .connection
        .execute(
            "INSERT INTO articles VALUES(?1,?2,?3)",
            params![
                identity.version() as u8,
                identity.digest().as_slice(),
                "https://fixture.example/other"
            ],
        )
        .unwrap();
    let c = command(9, scope(1), a.clone(), 0, ReadingDecision::Read(Some(4)));
    assert_eq!(store.apply(&c), Err(Failure::IdentityCollision));
    assert_eq!(store.state(scope(1), &a), Err(Failure::IdentityCollision));
    assert_eq!(store.read_receipt(c.operation_id), Ok(None));
    assert_eq!(
        store
            .connection
            .query_row("SELECT count(*) FROM decisions", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}

#[test]
fn invalid_integer_payload_is_rejected_before_acceptance() {
    let (_dir, _, mut store) = fixture();
    let a = article("integer");
    for c in [
        command(
            1,
            scope(1),
            a.clone(),
            0,
            ReadingDecision::Read(Some(u64::MAX)),
        ),
        command(
            2,
            scope(1),
            a.clone(),
            i64::MAX as u64,
            ReadingDecision::Saved(Some(2)),
        ),
    ] {
        assert_eq!(store.apply(&c), Err(Failure::InvalidInput));
        assert_eq!(store.read_receipt(c.operation_id), Ok(None));
    }
    assert_eq!(store.state(scope(1), &a).unwrap(), State::default());
}

#[test]
fn injected_precommit_failure_rolls_back_both_tables() {
    let (_dir, path, mut store) = fixture();
    let a = article("rollback");
    let c = command(1, scope(1), a.clone(), 0, ReadingDecision::Later(Some(8)));
    assert_eq!(
        store.apply_with_hook(&c, |phase| {
            assert_eq!(phase, Phase::BeforeCommit);
            Err(Failure::InjectedBeforeCommit)
        }),
        Err(Failure::InjectedBeforeCommit)
    );
    drop(store);
    let mut store = Store::open_existing(&path).unwrap();
    assert_eq!(store.read_receipt(c.operation_id), Ok(None));
    assert_eq!(store.state(scope(1), &a).unwrap(), State::default());
    assert_eq!(
        store
            .connection
            .query_row("SELECT count(*) FROM articles", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
    assert_eq!(store.apply(&c), Ok(Outcome::Committed(receipt(&c))));
}

#[test]
fn lost_ack_is_unknown_and_replay_recovers_same_receipt() {
    let (_dir, path, mut store) = fixture();
    let a = article("lost-ack");
    let c = command(1, scope(1), a.clone(), 0, ReadingDecision::Hidden(Some(7)));
    assert_eq!(
        store.apply_with_hook(&c, |phase| match phase {
            Phase::BeforeCommit => Ok(()),
            Phase::AfterCommitBeforeAck => Err(Failure::CommitUnknown),
        }),
        Err(Failure::CommitUnknown)
    );
    drop(store);
    let mut store = Store::open_existing(&path).unwrap();
    assert_eq!(store.read_receipt(c.operation_id), Ok(Some(receipt(&c))));
    assert_eq!(store.apply(&c), Ok(Outcome::Replayed(receipt(&c))));
    assert_eq!(store.state(scope(1), &a).unwrap().revision, 1);
}

#[test]
fn actual_receipt_insert_failure_never_leaves_the_updated_state() {
    let (_dir, path, mut store) = fixture();
    store
        .connection
        .execute_batch(
            "CREATE TRIGGER inject_receipt_error BEFORE INSERT ON receipts
         BEGIN SELECT RAISE(ABORT,'synthetic receipt rejection'); END;",
        )
        .unwrap();
    let c = command(
        1,
        scope(1),
        article("receipt-insert-error"),
        0,
        ReadingDecision::Read(Some(11)),
    );
    assert_eq!(store.apply(&c), Err(Failure::Database));
    drop(store);
    let mut store = Store::open_existing(&path).unwrap();
    assert_eq!(store.read_receipt(c.operation_id), Ok(None));
    assert_eq!(store.state(c.scope, &c.article).unwrap(), State::default());
    assert!(!check_article(&store.connection, &c.article).unwrap());
    store
        .connection
        .execute_batch("DROP TRIGGER inject_receipt_error")
        .unwrap();
    assert_eq!(store.apply(&c), Ok(Outcome::Committed(receipt(&c))));
}

#[test]
fn actual_sqlite_commit_error_is_unknown_until_reconciled() {
    let (_dir, path, mut store) = fixture();
    // A synthetic deferred constraint makes the real COMMIT operation fail
    // after the article, decision and receipt INSERTs have succeeded.
    store
        .connection
        .execute_batch(
            "CREATE TABLE injected_fault (
             identity_version INTEGER, digest BLOB,
             FOREIGN KEY(identity_version,digest) REFERENCES articles(identity_version,digest)
             DEFERRABLE INITIALLY DEFERRED
         );
         CREATE TRIGGER inject_commit_error AFTER INSERT ON receipts
         BEGIN INSERT INTO injected_fault VALUES(1,zeroblob(32)); END;",
        )
        .unwrap();
    let c = command(
        1,
        scope(1),
        article("real-commit-error"),
        0,
        ReadingDecision::Read(Some(11)),
    );
    let mut boundary_reached = false;
    assert_eq!(
        store.apply_with_hook(&c, |phase| {
            assert_eq!(phase, Phase::BeforeCommit);
            boundary_reached = true;
            Ok(())
        }),
        Err(Failure::CommitUnknown)
    );
    assert!(boundary_reached);
    drop(store);
    let mut store = Store::open_existing(&path).unwrap();
    // A fresh connection, not the original error, settles non-commit.
    assert_eq!(store.read_receipt(c.operation_id), Ok(None));
    assert_eq!(store.state(c.scope, &c.article).unwrap(), State::default());
    store
        .connection
        .execute_batch("DROP TRIGGER inject_commit_error; DROP TABLE injected_fault;")
        .unwrap();
    assert_eq!(store.apply(&c), Ok(Outcome::Committed(receipt(&c))));
}

#[test]
fn busy_writer_rejects_without_receipt_and_exact_retry_succeeds() {
    let (_dir, path, mut first) = fixture();
    let mut second = Store::open_existing(&path).unwrap();
    let a = article("busy");
    let c = command(1, scope(1), a.clone(), 0, ReadingDecision::Read(Some(5)));
    let hold = first
        .connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    assert_eq!(second.apply(&c), Err(Failure::Busy));
    assert_eq!(second.read_receipt(c.operation_id), Ok(None));
    assert_eq!(second.state(scope(1), &a).unwrap(), State::default());
    drop(hold);
    assert_eq!(second.apply(&c), Ok(Outcome::Committed(receipt(&c))));
}

#[test]
fn real_sqlite_full_at_synthetic_page_budget_has_no_partial_receipt() {
    let (_dir, path, mut store) = fixture();
    let kept = command(
        1,
        scope(1),
        article("kept"),
        0,
        ReadingDecision::Saved(Some(42)),
    );
    store.apply(&kept).unwrap();
    let page_count: i64 = store
        .connection
        .pragma_query_value(None, "page_count", |r| r.get(0))
        .unwrap();
    let effective: i64 = store
        .connection
        .query_row(&format!("PRAGMA max_page_count={page_count}"), [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(effective, page_count);
    let mut blocked = None;
    for i in 2..128 {
        let c = command(
            i,
            scope(1),
            article(&format!("large-{i}-{}", "x".repeat(3500))),
            0,
            ReadingDecision::Read(Some(99)),
        );
        match store.apply(&c) {
            Err(Failure::Full) => {
                blocked = Some(c);
                break;
            }
            Ok(Outcome::Committed(_)) => {}
            other => panic!("unexpected page-budget outcome: {other:?}"),
        }
    }
    let blocked = blocked.expect("SQLite returns SQLITE_FULL, without filling the real disk");
    assert_eq!(store.read_receipt(blocked.operation_id), Ok(None));
    assert!(!check_article(&store.connection, &blocked.article).unwrap());
    assert_eq!(
        store.state(scope(1), &blocked.article).unwrap(),
        State::default()
    );
    assert_eq!(
        store.read_receipt(kept.operation_id),
        Ok(Some(receipt(&kept)))
    );
    drop(store);
    let mut store = Store::open_existing(&path).unwrap();
    assert_eq!(
        store
            .state(scope(1), &kept.article)
            .unwrap()
            .decisions
            .saved_at_ms,
        Some(42)
    );
    assert_eq!(store.read_receipt(blocked.operation_id), Ok(None));
    // Release the synthetic page constraint; the original UUID still works.
    let limit = page_count + 64;
    let effective: i64 = store
        .connection
        .query_row(&format!("PRAGMA max_page_count={limit}"), [], |r| r.get(0))
        .unwrap();
    assert_eq!(effective, limit);
    assert_eq!(
        store.apply(&blocked),
        Ok(Outcome::Committed(receipt(&blocked)))
    );
    assert_eq!(
        store
            .state(scope(1), &blocked.article)
            .unwrap()
            .decisions
            .read_at_ms,
        Some(99)
    );
}

#[test]
fn legacy_and_cache_files_are_neither_reinitialized_nor_used_for_receipts() {
    let (dir, path, mut store) = fixture();
    let legacy = dir.path().join("synthetic-legacy.sqlite");
    let cache = dir.path().join("synthetic-cache.sqlite");
    {
        let old = Connection::open(&legacy).unwrap();
        old.execute_batch("CREATE TABLE old_keys(id TEXT PRIMARY KEY); INSERT INTO old_keys VALUES('old-article-id');").unwrap();
    }
    let before = fs::read(&legacy).unwrap();
    fs::write(&cache, b"synthetic corrupted cache").unwrap();
    assert!(matches!(Store::create(&legacy), Err(Failure::Io)));
    assert!(matches!(
        Store::open_existing(&legacy),
        Err(Failure::WrongStore)
    ));
    let c = command(
        1,
        scope(1),
        article("separate"),
        0,
        ReadingDecision::Read(Some(5)),
    );
    store.apply(&c).unwrap();
    drop(store);
    let store = Store::open_existing(&path).unwrap();
    assert_eq!(store.read_receipt(c.operation_id), Ok(Some(receipt(&c))));
    assert_eq!(fs::read(&legacy).unwrap(), before);
    assert_eq!(fs::read(&cache).unwrap(), b"synthetic corrupted cache");
}

fn crash_command() -> Command {
    command(
        99,
        scope(1),
        article("crash-boundary"),
        0,
        ReadingDecision::Saved(Some(123)),
    )
}

// Only the test harness sets these synthetic paths. This child blocks at
// the requested transaction boundary until the parent terminates it.
#[test]
fn crash_child() {
    let Some(path) = std::env::var_os("SIFT_RECEIPTS_TEST_DATABASE") else {
        return;
    };
    let ready = std::env::var_os("SIFT_RECEIPTS_TEST_READY").unwrap();
    let boundary = match std::env::var("SIFT_RECEIPTS_TEST_BOUNDARY")
        .unwrap()
        .as_str()
    {
        "before" => Phase::BeforeCommit,
        "after" => Phase::AfterCommitBeforeAck,
        _ => panic!("invalid synthetic boundary"),
    };
    let mut store = Store::open_existing(Path::new(&path)).unwrap();
    store
        .apply_with_hook(&crash_command(), |phase| {
            if phase == boundary {
                let temporary = Path::new(&ready).with_extension("tmp");
                fs::write(&temporary, b"boundary reached").unwrap();
                fs::rename(temporary, &ready).unwrap();
                // The timeout is only a fail-safe; parent kills this worker.
                let deadline = Instant::now() + Duration::from_secs(20);
                while Instant::now() < deadline {
                    thread::sleep(Duration::from_millis(10));
                }
                panic!("parent did not terminate the synthetic child");
            }
            Ok(())
        })
        .unwrap();
    panic!("child unexpectedly returned acknowledgement");
}

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn kill_at_boundary(boundary: &str) {
    let (dir, path, store) = fixture();
    drop(store);
    let ready = dir.path().join("ready");
    let mut child = ChildGuard(
        ProcessCommand::new(std::env::current_exe().unwrap())
            .args(["--exact", "probe::tests::crash_child", "--nocapture"])
            .env("SIFT_RECEIPTS_TEST_DATABASE", &path)
            .env("SIFT_RECEIPTS_TEST_READY", &ready)
            .env("SIFT_RECEIPTS_TEST_BOUNDARY", boundary)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready.exists() {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "child exited before boundary"
        );
        assert!(
            Instant::now() < deadline,
            "timeout waiting for child boundary"
        );
        thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fs::read(&ready).unwrap(), b"boundary reached");
    child.0.kill().unwrap();
    assert!(!child.0.wait().unwrap().success());
    let c = crash_command();
    let mut store = Store::open_existing(&path).unwrap();
    if boundary == "before" {
        assert_eq!(store.read_receipt(c.operation_id), Ok(None));
        assert_eq!(store.state(c.scope, &c.article).unwrap(), State::default());
        assert_eq!(store.apply(&c), Ok(Outcome::Committed(receipt(&c))));
    } else {
        assert_eq!(store.read_receipt(c.operation_id), Ok(Some(receipt(&c))));
        assert_eq!(store.apply(&c), Ok(Outcome::Replayed(receipt(&c))));
    }
    assert_eq!(store.state(c.scope, &c.article).unwrap().revision, 1);
    assert_eq!(
        store
            .state(c.scope, &c.article)
            .unwrap()
            .decisions
            .saved_at_ms,
        Some(123)
    );
}

#[test]
fn forced_process_termination_before_commit_is_atomic() {
    kill_at_boundary("before");
}

#[test]
fn forced_process_termination_after_commit_before_ack_recovers() {
    kill_at_boundary("after");
}
