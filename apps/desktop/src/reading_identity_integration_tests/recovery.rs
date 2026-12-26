use rune::{Env, Runtime};
use siftivra_user_store::ReadingStore;

use super::*;

fn connect_synthetic_article(state: &mut State) -> FeedItem {
    let node = siftivra_api::RemoteNodeIdentity::new(ENDPOINT, "synthetic-node").unwrap();
    load_feed(state, ENDPOINT, vec![article("feed-id", URL)]);
    state.use_reading_scope(crate::state::node_reading_scope(&node));
    state.remote_feed_node = Some(node);
    state.feed_items[0].clone()
}

fn exercise_load_retry(profile: PathBuf) {
    use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
    use siftivra_user_store::{ReadingCommand, ReadingScope};

    let mut store = ReadingStore::create(&profile).unwrap();
    let scope =
        ReadingScope::new(ENDPOINT, "synthetic-node", "local", "default", "latestnews").unwrap();
    let command = ReadingCommand::new(
        uuid::Uuid::new_v4(),
        scope,
        CanonicalArticleUrl::parse(URL).unwrap(),
        0,
        ReadingDecision::Saved(Some(1)),
    )
    .unwrap();
    store.apply(&command).unwrap();
    drop(store);
    let db =
        rusqlite::Connection::open(profile.join(siftivra_user_store::READING_DB_FILE)).unwrap();
    db.execute(
        "UPDATE articles SET canonical_url=?1",
        ["https://articles.example/wrong"],
    )
    .unwrap();

    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let item = connect_synthetic_article(&mut state);
    poll_until(&mut state, State::reader_retry_available);
    assert!(!state.article_action_active(&item, ReadingStatus::Saved));
    db.execute("UPDATE articles SET canonical_url=?1", [URL])
        .unwrap();
    drop(db);
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    assert!(runtime.find("retry-url-reading").is_some());
    runtime.click("retry-url-reading");
    runtime.frame(0.0);
    let mut state = runtime.state;
    poll_until(&mut state, |state| {
        state.article_action_active(&item, ReadingStatus::Saved)
    });
    stop_writer(&mut state);
}

#[test]
fn failed_url_load_can_be_retried_after_repair() {
    const CHILD: &str = "SIFTIVRA_TEST_READING_LOAD_RETRY";
    if std::env::var_os(CHILD).is_some() {
        exercise_load_retry(PathBuf::from(
            std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap(),
        ));
        return;
    }
    let parent = TestDirectory::new("reading-load-retry");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "reading_identity_integration_tests::recovery::failed_url_load_can_be_retried_after_repair", "--nocapture"])
        .env(CHILD, "1")
        .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
        .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
        .output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn exercise_session_end_with_unconfirmed_write(profile: PathBuf) {
    use crate::state::on_quit_request_with_reason;
    use rune::{QuitReason, QuitResponse, Tx};

    drop(ReadingStore::create(&profile).unwrap());
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let item = connect_synthetic_article(&mut state);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        state.poll_reader_identity();
        if state.set_article_reading_status(&item, ReadingStatus::Saved) {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    poll_until(&mut state, |state| {
        state.article_action_active(&item, ReadingStatus::Saved)
    });
    let blocker =
        rusqlite::Connection::open(profile.join(siftivra_user_store::READING_DB_FILE)).unwrap();
    blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
    assert!(state.set_article_reading_status(&item, ReadingStatus::Read));
    assert!(state.reader_has_unconfirmed_write());
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::SessionEnd, &mut Tx::default()),
        QuitResponse::Quit
    );
    blocker.execute_batch("ROLLBACK").unwrap();
    let report =
        siftivra_user_store::reap_deferred_reading_writer(Instant::now() + Duration::from_secs(5))
            .unwrap();
    assert_eq!(
        report.outcome,
        siftivra_user_store::ReadingWriterReap::Reaped
    );
}

#[test]
fn session_end_records_unconfirmed_url_write() {
    const CHILD: &str = "SIFTIVRA_TEST_READING_SESSION_END";
    if std::env::var_os(CHILD).is_some() {
        exercise_session_end_with_unconfirmed_write(PathBuf::from(
            std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap(),
        ));
        return;
    }
    let parent = TestDirectory::new("reading-session-end");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "reading_identity_integration_tests::recovery::session_end_records_unconfirmed_url_write", "--nocapture"])
        .env(CHILD, "1")
        .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
        .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
        .output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("url_write_unconfirmed=true"), "{stderr}");
}

fn exercise_normal_quit_with_pending_url_write(profile: PathBuf) {
    use crate::state::{PendingQuitAction, on_quit_request_with_reason};
    use rune::{QuitReason, QuitResponse, Tx};
    use siftivra_user_store::ReadingStore;

    drop(ReadingStore::create(&profile).unwrap());
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let item = connect_synthetic_article(&mut state);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        state.poll_reader_identity();
        if state.set_article_reading_status(&item, ReadingStatus::Saved) {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    let command = state.reader_identity.pending_command_for_test().unwrap();
    assert!(state.reader_has_unconfirmed_write());
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    loop {
        state.poll_reader_identity();
        if let Some(action) = state.poll_pending_quit() {
            assert_eq!(action, PendingQuitAction::Reissue(QuitReason::User));
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    assert!(!state.reader_has_unconfirmed_write());
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Quit
    );
    stop_writer(&mut state);
    let mut store = ReadingStore::open(&profile).unwrap();
    let receipt = store.receipt(&command).unwrap().unwrap();
    assert_eq!(receipt.revision, 1);
    let scope = siftivra_user_store::ReadingScope::new(
        ENDPOINT,
        "synthetic-node",
        "local",
        "default",
        "latestnews",
    )
    .unwrap();
    let article = siftivra_core::vnext::CanonicalArticleUrl::parse(URL).unwrap();
    assert!(
        store
            .load(&scope, &article)
            .unwrap()
            .decisions
            .saved_at_ms
            .is_some()
    );
    assert_eq!(
        store.apply(&command),
        Ok(siftivra_user_store::ReadingOutcome::Replayed(receipt))
    );
    let db =
        rusqlite::Connection::open(profile.join(siftivra_user_store::READING_DB_FILE)).unwrap();
    let count: i64 = db
        .query_row("SELECT count(*) FROM receipts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn normal_quit_waits_for_original_url_write_and_receipt() {
    const CHILD: &str = "SIFTIVRA_TEST_READING_NORMAL_QUIT";
    if std::env::var_os(CHILD).is_some() {
        exercise_normal_quit_with_pending_url_write(PathBuf::from(
            std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap(),
        ));
        return;
    }
    let parent = TestDirectory::new("reading-normal-quit");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "reading_identity_integration_tests::recovery::normal_quit_waits_for_original_url_write_and_receipt", "--nocapture"])
        .env(CHILD, "1")
        .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
        .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
        .output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn exercise_unconfirmed_quit(profile: PathBuf, mode: &str) {
    use crate::state::{PendingQuitAction, on_quit_request_with_reason};
    use rune::{Env, QuitReason, QuitResponse, Runtime, Tx};

    drop(ReadingStore::create(&profile).unwrap());
    let db =
        rusqlite::Connection::open(profile.join(siftivra_user_store::READING_DB_FILE)).unwrap();
    let unknown = mode != "timeout";
    if unknown {
        db.execute_batch(
            "CREATE TABLE test_parent (id INTEGER PRIMARY KEY);
             CREATE TABLE test_child (id INTEGER REFERENCES test_parent(id) DEFERRABLE INITIALLY DEFERRED);
             CREATE TRIGGER reject_commit AFTER INSERT ON receipts
             BEGIN INSERT INTO test_child VALUES (1); END;",
        ).unwrap();
    }
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let item = connect_synthetic_article(&mut state);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        state.poll_reader_identity();
        if state.set_article_reading_status(&item, ReadingStatus::Saved) {
            break;
        }
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(2));
    }
    let command = state.reader_identity.pending_command_for_test().unwrap();
    if unknown {
        poll_until(&mut state, State::reader_has_uncertain_write);
    }
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    if !unknown {
        state.pending_quit_deadline = Some(Instant::now());
        assert_eq!(state.poll_pending_quit(), None);
    }
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    if mode == "retry" {
        db.execute_batch(
            "DROP TRIGGER reject_commit; DROP TABLE test_child; DROP TABLE test_parent;",
        )
        .unwrap();
        runtime.click("quit-retry-unknown-reading");
        runtime.frame(0.0);
        let mut state = runtime.state;
        // A submitted retry must remain in Saving until its result is polled.
        assert_eq!(state.poll_pending_quit(), None);
        assert!(matches!(
            state.pending_quit,
            crate::state::PendingQuitState::Saving { .. }
        ));
        loop {
            state.poll_reader_identity();
            if let Some(action) = state.poll_pending_quit() {
                assert_eq!(action, PendingQuitAction::Reissue(QuitReason::User));
                break;
            }
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
            QuitResponse::Quit
        );
        stop_writer(&mut state);
        let store = ReadingStore::open(profile).unwrap();
        assert_eq!(store.receipt(&command).unwrap().unwrap().revision, 1);
        let count: i64 = db
            .query_row("SELECT count(*) FROM receipts", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        return;
    }
    if unknown {
        assert!(runtime.find("quit-retry-unknown-reading").is_some());
        assert!(runtime.find("quit-unresolved-reading").is_some());
    } else {
        assert!(runtime.find("quit-unconfirmed-reading").is_some());
    }
    assert!(runtime.find("quit-cancel").is_some());
    runtime.click("quit-cancel");
    runtime.frame(0.0);
    let mut state = runtime.state;
    assert_eq!(state.poll_pending_quit(), Some(PendingQuitAction::Cancel));
    assert!(state.reader_has_unconfirmed_write() || state.reader_has_uncertain_write());
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    if !unknown {
        state.pending_quit_deadline = Some(Instant::now());
        assert_eq!(state.poll_pending_quit(), None);
    }
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click(if unknown {
        "quit-unresolved-reading"
    } else {
        "quit-unconfirmed-reading"
    });
    runtime.frame(0.0);
    let mut state = runtime.state;
    assert_eq!(
        state.poll_pending_quit(),
        Some(PendingQuitAction::Reissue(QuitReason::User))
    );
    assert_eq!(
        on_quit_request_with_reason(&mut state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Quit
    );
    stop_writer(&mut state);
    let store = ReadingStore::open(profile).unwrap();
    let receipt = store.receipt(&command).unwrap();
    if unknown {
        assert_eq!(receipt, None);
    } else {
        assert!(receipt.is_some());
    }
}

#[test]
fn url_unconfirmed_quit_requires_a_decision_and_can_exit() {
    const CHILD: &str = "SIFTIVRA_TEST_URL_QUIT_DECISION";
    if let Some(mode) = std::env::var_os(CHILD) {
        exercise_unconfirmed_quit(
            PathBuf::from(std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap()),
            &mode.to_string_lossy(),
        );
        return;
    }
    for mode in ["unknown", "timeout", "retry"] {
        let parent = TestDirectory::new("reading-quit-decision");
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "reading_identity_integration_tests::recovery::url_unconfirmed_quit_requires_a_decision_and_can_exit", "--nocapture"])
            .env(CHILD, mode)
            .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
            .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
            .output().unwrap();
        assert!(
            output.status.success(),
            "{mode}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

fn exercise_startup_retry(profile: PathBuf) {
    fs::write(&profile, b"synthetic invalid profile").unwrap();
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    poll_until(&mut state, State::reader_retry_available);
    fs::remove_file(&profile).unwrap();
    drop(ReadingStore::create(&profile).unwrap());

    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    assert!(runtime.find("retry-url-reading").is_some());
    runtime.click("retry-url-reading");
    runtime.frame(0.0);
    let mut state = runtime.state;
    state.refresh_fixture();
    let item = state.feed_items[0].clone();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        state.poll_reader_identity();
        if state.set_article_reading_status(&item, ReadingStatus::Saved) {
            break;
        }
        assert!(Instant::now() < deadline, "profile did not recover");
        thread::sleep(Duration::from_millis(2));
    }
    poll_until(&mut state, |state| {
        state.article_action_active(&item, ReadingStatus::Saved)
    });
    stop_writer(&mut state);
}

#[test]
fn startup_failure_can_be_retried_from_the_ui() {
    const CHILD: &str = "SIFTIVRA_TEST_READING_STARTUP";
    if std::env::var_os(CHILD).is_some() {
        exercise_startup_retry(PathBuf::from(
            std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap(),
        ));
        return;
    }
    let parent = TestDirectory::new("reading-startup");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "reading_identity_integration_tests::recovery::startup_failure_can_be_retried_from_the_ui", "--nocapture"])
        .env(CHILD, "1")
        .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
        .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
        .output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
