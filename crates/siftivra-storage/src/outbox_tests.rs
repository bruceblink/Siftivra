use super::{outbox::*, test_support::TempDatabase, *};
use rusqlite::Connection;
use std::fs;

fn identity() -> OutboxIdentity {
    OutboxIdentity::new("origin-1", "epoch-1", "account", "profile").unwrap()
}
fn scope(node: &str) -> StorageScope {
    StorageScope::new(node, "v1", "account", "profile", "query").unwrap()
}
fn new_queue() -> (TempDatabase, ReadingOutbox) {
    let db = TempDatabase::new();
    fs::remove_file(&db.path).unwrap();
    let queue = ReadingOutbox::create(&db.path, identity()).unwrap();
    (db, queue)
}

#[test]
fn admission_reopen_monotonic_and_stale_ack() {
    let (db, mut queue) = new_queue();
    let old = queue
        .admit(&scope("node"), "article", ReadingStatus::Saved, 9)
        .unwrap();
    let current = queue
        .admit(&scope("node"), "article", ReadingStatus::Unread, 1)
        .unwrap();
    assert_eq!(current.revision(), 2);
    assert!(!queue.acknowledge(&old).unwrap());
    drop(queue);
    let mut queue = ReadingOutbox::open(&db.path, identity()).unwrap();
    assert_eq!(queue.pending().unwrap(), vec![current.clone()]);
    assert!(queue.acknowledge(&current).unwrap());
    assert!(!queue.acknowledge(&current).unwrap());
    drop(queue);
    let mut queue = ReadingOutbox::open(&db.path, identity()).unwrap();
    assert!(queue.pending().unwrap().is_empty());
    assert_eq!(
        queue
            .admit(&scope("node"), "article", ReadingStatus::Read, 0)
            .unwrap()
            .revision(),
        3
    );
}

#[test]
fn separate_scope_and_pairing_are_enforced() {
    let (db, mut queue) = new_queue();
    let first = queue
        .admit(&scope("a"), "same", ReadingStatus::Saved, 0)
        .unwrap();
    let second = queue
        .admit(&scope("b"), "same", ReadingStatus::Hidden, 0)
        .unwrap();
    let other = StorageScope::new("a", "v1", "other", "profile", "query").unwrap();
    assert!(matches!(
        queue.admit(&other, "same", ReadingStatus::Read, 0),
        Err(OutboxError::InvalidIntent)
    ));
    let other_profile = StorageScope::new("a", "v1", "account", "other", "query").unwrap();
    assert!(matches!(
        queue.admit(&other_profile, "same", ReadingStatus::Read, 0),
        Err(OutboxError::InvalidIntent)
    ));
    assert_eq!(queue.pending().unwrap(), vec![first, second]);
    drop(queue);
    let wrong = OutboxIdentity::new("origin-1", "epoch-2", "account", "profile").unwrap();
    let before = fs::read(&db.path).unwrap();
    assert!(matches!(
        ReadingOutbox::open(&db.path, wrong),
        Err(OutboxError::PairingMismatch)
    ));
    assert_eq!(fs::read(&db.path).unwrap(), before);
}

#[test]
fn independent_admission_when_real_storage_locked_or_path_blocked() {
    let (db, mut queue) = new_queue();
    let target = TempDatabase::new();
    let storage = Storage::open(&target.path).unwrap();
    let lock = Connection::open(&target.path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    let intent = queue
        .admit(&scope("node"), "locked", ReadingStatus::Saved, 0)
        .unwrap();
    assert_eq!(
        storage.get_reading_state(&scope("node"), "locked").unwrap(),
        ReadingStatus::Unread
    );
    lock.execute_batch("ROLLBACK").unwrap();
    drop(lock);
    drop(storage);
    fs::remove_file(&target.path).unwrap();
    fs::create_dir(&target.path).unwrap();
    assert!(Storage::open(&target.path).is_err());
    let next = queue
        .admit(&scope("node"), "blocked", ReadingStatus::Hidden, 0)
        .unwrap();
    drop(queue);
    assert_eq!(
        ReadingOutbox::open(&db.path, identity())
            .unwrap()
            .pending()
            .unwrap(),
        vec![intent, next]
    );
}

#[test]
fn actual_queue_write_and_ack_failure_preserve_pending() {
    let (db, mut queue) = new_queue();
    let intent = queue
        .admit(&scope("node"), "a", ReadingStatus::Saved, 0)
        .unwrap();
    let lock = Connection::open(&db.path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(matches!(
        queue.admit(&scope("node"), "b", ReadingStatus::Hidden, 0),
        Err(OutboxError::Sqlite(_))
    ));
    assert!(matches!(
        queue.acknowledge(&intent),
        Err(OutboxError::Sqlite(_))
    ));
    lock.execute_batch("ROLLBACK").unwrap();
    assert_eq!(queue.pending().unwrap(), vec![intent]);
    assert_eq!(
        queue
            .admit(&scope("node"), "b", ReadingStatus::Hidden, 0)
            .unwrap()
            .revision(),
        2
    );
}

#[test]
fn capacity_allows_replacement_and_rejects_new_keys() {
    let (_db, mut queue) = new_queue();
    for i in 0..OUTBOX_MAX_PENDING {
        queue
            .admit(
                &scope("node"),
                &format!("article-{i}"),
                ReadingStatus::Saved,
                0,
            )
            .unwrap();
    }
    assert!(matches!(
        queue.admit(&scope("node"), "extra", ReadingStatus::Saved, 0),
        Err(OutboxError::Capacity)
    ));
    let last = queue
        .admit(&scope("node"), "article-0", ReadingStatus::Hidden, 0)
        .unwrap();
    assert_eq!(last.revision(), 257);
    assert_eq!(queue.pending().unwrap().len(), 256);
}

#[test]
fn byte_budget_is_independent_of_item_count() {
    let (_db, mut queue) = new_queue();
    let node = "界".repeat(160);
    let mut accepted = 0;
    for i in 0..OUTBOX_MAX_PENDING {
        let article = format!("{i:03}{}", "界".repeat(509));
        match queue.admit(&scope(&node), &article, ReadingStatus::Saved, 0) {
            Ok(_) => accepted += 1,
            Err(OutboxError::Capacity) => break,
            Err(e) => panic!("unexpected error: {e:?}"),
        }
    }
    assert!(accepted > 0 && accepted < OUTBOX_MAX_PENDING);
    assert_eq!(queue.pending().unwrap().len(), accepted);
}

#[test]
fn missing_existing_and_invalid_queue_fail_closed() {
    let db = TempDatabase::new();
    assert!(ReadingOutbox::create(&db.path, identity()).is_err());
    assert!(ReadingOutbox::open(&db.path, identity()).is_err());
    fs::remove_file(&db.path).unwrap();
    assert!(ReadingOutbox::open(&db.path, identity()).is_err());
    assert!(!db.path.exists());
    let mut queue = ReadingOutbox::create(&db.path, identity()).unwrap();
    assert!(matches!(
        queue.admit(&scope("node"), "", ReadingStatus::Saved, 0),
        Err(OutboxError::InvalidIntent)
    ));
    assert!(matches!(
        queue.admit(&scope("node"), "article", ReadingStatus::Saved, -1),
        Err(OutboxError::InvalidIntent)
    ));
    drop(queue);
    let conn = Connection::open(&db.path).unwrap();
    conn.execute("UPDATE outbox_meta SET schema_version=99", [])
        .unwrap();
    drop(conn);
    assert!(matches!(
        ReadingOutbox::open(&db.path, identity()),
        Err(OutboxError::UnsupportedSchema)
    ));
}

#[cfg(unix)]
#[test]
fn permissions_and_symlink_refusal() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let (db, queue) = new_queue();
    drop(queue);
    assert_eq!(
        fs::metadata(&db.path).unwrap().permissions().mode() & 0o077,
        0
    );
    let link = TempDatabase::new();
    fs::remove_file(&link.path).unwrap();
    symlink(&db.path, &link.path).unwrap();
    assert!(matches!(
        ReadingOutbox::open(&link.path, identity()),
        Err(OutboxError::InvalidPath)
    ));
    assert!(ReadingOutbox::create(&link.path, identity()).is_err());
}

#[cfg(unix)]
#[test]
fn sigkill_after_durable_admission_recovers_in_new_process() {
    use std::io::{BufRead, BufReader};
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, Stdio};
    use std::sync::mpsc;
    use std::time::Duration;
    let (db, queue) = new_queue();
    drop(queue);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "outbox_tests::admission_child", "--nocapture"])
        .env("SIFTIVRA_OUTBOX_TEST_CHILD", &db.path)
        .stdout(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line == "OUTBOX_COMMITTED" {
                let _ = tx.send(());
                break;
            }
        }
    });
    let ready = rx.recv_timeout(Duration::from_secs(10));
    let kill = child.kill();
    let status = child.wait().unwrap();
    reader.join().unwrap();
    ready.expect("admission barrier reached");
    kill.unwrap();
    assert_eq!(status.signal(), Some(9));
    let mut queue = ReadingOutbox::open(&db.path, identity()).unwrap();
    let pending = queue.pending().unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].status(), ReadingStatus::Saved);
    assert_eq!(pending[0].revision(), 1);
    assert_eq!(
        queue
            .admit(&scope("node"), "after", ReadingStatus::Hidden, 0)
            .unwrap()
            .revision(),
        2
    );
}
#[cfg(unix)]
#[test]
fn admission_child() {
    use std::io::Write;
    let Some(path) = std::env::var_os("SIFTIVRA_OUTBOX_TEST_CHILD") else {
        return;
    };
    let mut queue = ReadingOutbox::open(std::path::Path::new(&path), identity()).unwrap();
    queue
        .admit(&scope("node"), "before", ReadingStatus::Saved, 0)
        .unwrap();
    println!("OUTBOX_COMMITTED");
    std::io::stdout().flush().unwrap();
    // Parent holds stdin open until SIGKILL; no timing assumption.
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
}
