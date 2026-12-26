use std::path::PathBuf;
use std::process::Command;

use super::*;

const CHILD_PROFILE: &str = "SIFTIVRA_TEST_READING_STORE_CHILD_PROFILE";

#[test]
fn child_commits_without_acknowledgement() {
    let Some(profile) = std::env::var_os(CHILD_PROFILE) else {
        return;
    };
    let profile = PathBuf::from(profile).canonicalize().unwrap();
    let temporary = std::env::temp_dir().canonicalize().unwrap();
    assert!(profile.starts_with(&temporary));
    assert!(
        profile
            .parent()
            .and_then(|path| path.file_name())
            .is_some_and(|name| {
                name.to_string_lossy()
                    .starts_with("siftivra-user-store-test-")
            })
    );
    let mut store = ReadingStore::open(profile).unwrap();
    let operation = command(
        7,
        scope(5),
        article("child"),
        0,
        ReadingDecision::Saved(Some(20)),
    );
    assert_eq!(
        store.apply(&operation),
        Ok(ReadingOutcome::Committed(receipt(7, 1)))
    );
    // The parent receives only the process exit code, as if the acknowledgement
    // was lost after the database committed.
    std::process::exit(73);
}

#[test]
fn committed_operation_is_recovered_after_child_exits_before_ack() {
    let directory = TestDirectory::new();
    drop(store(&directory));
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "process::child_commits_without_acknowledgement",
            "--nocapture",
        ])
        .env(CHILD_PROFILE, directory.profile())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(73), "child did not reach commit");
    let mut reopened = ReadingStore::open(directory.profile()).unwrap();
    let article = article("child");
    let operation = command(
        7,
        scope(5),
        article.clone(),
        0,
        ReadingDecision::Saved(Some(20)),
    );
    assert_eq!(reopened.receipt(&operation), Ok(Some(receipt(7, 1))));
    assert_eq!(
        reopened.apply(&operation),
        Ok(ReadingOutcome::Replayed(receipt(7, 1)))
    );
    let state = reopened.load(&scope(5), &article).unwrap();
    assert_eq!(state.revision, 1);
    assert_eq!(state.decisions.saved_at_ms, Some(20));
}
