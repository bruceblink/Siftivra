#![cfg(unix)]

use super::test_support::{TempDatabase, scope};
use super::*;
use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

const PROBE_ENV: &str = "SIFTIVRA_STORAGE_SIGKILL_PROBE";
const READY_ENV: &str = "SIFTIVRA_STORAGE_SIGKILL_READY";

#[test]
fn sigkill_process_does_not_publish_partial_transaction() {
    let database = TempDatabase::new();
    let data_scope = scope("node", "feed");
    {
        let mut storage = Storage::open(&database.path).unwrap();
        storage
            .put_cache_snapshot(&data_scope, 10, b"before", true)
            .unwrap();
        storage
            .set_reading_state(&data_scope, "article-before", ReadingStatus::Read, 10)
            .unwrap();
    }

    let ready_path = database.path.with_extension("sigkill-ready");
    let _ = fs::remove_file(&ready_path);
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "sigkill_recovery_tests::sigkill_probe_child",
            "--nocapture",
        ])
        .env(PROBE_ENV, &database.path)
        .env(READY_ENV, &ready_path)
        .spawn()
        .expect("start SIGKILL recovery probe child");

    let deadline = Instant::now() + Duration::from_secs(5);
    while !ready_path.exists() && Instant::now() < deadline {
        if let Some(status) = child.try_wait().expect("poll SIGKILL probe child") {
            panic!("SIGKILL probe exited before opening its transaction: {status}");
        }
        thread::sleep(Duration::from_millis(10));
    }
    if !ready_path.exists() {
        let _ = child.kill();
        let _ = child.wait();
        let _ = fs::remove_file(&ready_path);
        panic!("SIGKILL probe did not reach its transaction");
    }

    child.kill().expect("send SIGKILL to recovery probe child");
    let status = child.wait().expect("wait for SIGKILL recovery probe child");
    assert_eq!(
        status.signal(),
        Some(9),
        "probe must terminate with SIGKILL"
    );
    let _ = fs::remove_file(&ready_path);

    let reopened = Storage::open(&database.path).unwrap();
    assert_eq!(
        reopened
            .get_cache_snapshot(&data_scope)
            .unwrap()
            .unwrap()
            .payload,
        b"before"
    );
    assert_eq!(
        reopened
            .get_reading_state(&data_scope, "article-before")
            .unwrap(),
        ReadingStatus::Read
    );
    assert_eq!(
        reopened
            .get_reading_state(&data_scope, "article-after")
            .unwrap(),
        ReadingStatus::Unread
    );
}

#[test]
fn sigkill_probe_child() {
    let Some(path) = std::env::var_os(PROBE_ENV) else {
        return;
    };
    let ready_path = std::env::var_os(READY_ENV).expect("SIGKILL probe ready path");
    let mut storage = Storage::open(path).unwrap();
    let result: Result<(), StorageError> = storage.write_transaction(|transaction| {
        transaction.execute(
            "INSERT OR REPLACE INTO cache_snapshot (node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete) VALUES ('node', 'v1', 'account', 'feed', 20, 'after', 1)",
            [],
        )?;
        transaction.execute(
            "UPDATE reading_state SET status = 'hidden', updated_at_ms = 20 WHERE node_scope = 'node' AND account_scope = 'account' AND profile = 'profile' AND article_key = 'article-before'",
            [],
        )?;
        transaction.execute(
            "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES ('node', 'account', 'profile', 'article-after', 'saved', 20)",
            [],
        )?;
        fs::write(ready_path, b"transaction-open")?;
        loop {
            thread::sleep(Duration::from_secs(60));
        }
    });
    let _ = result;
}
