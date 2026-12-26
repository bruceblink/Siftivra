//! Exercise the desktop's displayed article identities across workspaces.

use std::thread;
use std::time::{Duration, Instant};
use std::{fs, path::PathBuf, process::Command, sync::Arc};

use rune::TextEdit;
use serde_json::json;
use siftivra_contract::project_article_event_page;
use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::{FeedStatus, HistorySearchResult};
use crate::state::{State, Workspace};

#[path = "reading_identity_integration_tests/pagination.rs"]
mod pagination;
#[path = "reading_identity_integration_tests/recovery.rs"]
mod recovery;

const ENDPOINT: &str = "https://service.example";
const URL: &str = "https://articles.example/shared";

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new(label: &str) -> Self {
        let path = std::env::temp_dir().join(format!("siftivra-{label}-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn article(id: &str, url: &str) -> FeedItem {
    FeedItem::new(id, "Synthetic article", url, "2026-12-20T03:00:00Z", "rss")
}

fn wait_for_result(state: &mut State) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !state.poll_remote() {
        assert!(Instant::now() < deadline, "desktop result timed out");
        thread::sleep(Duration::from_millis(2));
    }
}

fn load_feed(state: &mut State, endpoint: &str, items: Vec<FeedItem>) {
    state.remote_base_url = TextEdit::new(endpoint);
    state.set_workspace(Workspace::Feed);
    state.begin_remote_refresh_with(move |_| Ok(items));
    wait_for_result(state);
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
}

fn load_history(state: &mut State, item: FeedItem) {
    state.set_workspace(Workspace::History);
    state.begin_history_refresh_with_snapshot("rust", move |_, _| {
        let mut result = HistorySearchResult::session_only(vec![item]);
        result
            .event_ids
            .insert("history-id".into(), "event-id".into());
        Ok(result)
    });
    wait_for_result(state);
    assert_eq!(state.status, FeedStatus::HistoryRefreshed);
}

fn load_event(state: &mut State) {
    state.begin_history_event_refresh_with_load_error("history-id", |request| {
        let body = json!({
            "data": {
                "eventId": "event-id",
                "canonicalEventId": "event-id",
                "registeredAt": 1780000000000_u64,
                "items": [{
                    "articleKey": "event-article-id",
                    "canonicalUrl": URL,
                    "title": "Event article",
                    "sourceIds": ["rss"],
                    "item": {"id": "event-article-id", "title": "Event article", "url": URL}
                }]
            },
            "meta": {"generatedAt": 1780000000000_u64, "itemCount": 1, "limit": 30},
            "errors": []
        });
        Ok(project_article_event_page(body, request).unwrap())
    });
    wait_for_result(state);
    assert_eq!(state.status, FeedStatus::HistoryEventRefreshed);
}

#[test]
fn displayed_feed_history_and_event_share_url_reading_state() {
    let mut state = State::default();
    load_feed(
        &mut state,
        ENDPOINT,
        vec![article("feed-id", "https://ARTICLES.example:443/shared")],
    );
    let feed = state.feed_items[0].clone();
    assert!(state.set_article_reading_status(&feed, ReadingStatus::Saved));

    load_history(&mut state, article("history-id", URL));
    let history = state.feed_items[0].clone();
    assert_eq!(state.article_reading_status(&history), ReadingStatus::Saved);
    load_event(&mut state);
    let event = state.history_event_items()[0].clone();
    assert_eq!(state.article_reading_status(&event), ReadingStatus::Saved);
    assert!(state.set_article_reading_status(&event, ReadingStatus::Read));
    assert!(state.article_action_active(&feed, ReadingStatus::Saved));
    assert!(state.article_action_active(&feed, ReadingStatus::Read));
    assert!(state.toggle_article_reading(&event, ReadingStatus::Saved));
    assert!(!state.article_action_active(&feed, ReadingStatus::Saved));
    assert!(state.article_action_active(&feed, ReadingStatus::Read));
}

#[test]
fn event_row_selects_detail_and_independent_actions_update_saved_count() {
    use rune::{Env, Runtime};

    let mut state = State::default();
    load_feed(&mut state, ENDPOINT, vec![article("feed-id", URL)]);
    let feed = state.feed_items[0].clone();
    assert!(state.set_article_reading_status(&feed, ReadingStatus::Saved));
    assert!(state.set_article_reading_status(&feed, ReadingStatus::Read));
    assert!(state.set_article_reading_status(&feed, ReadingStatus::Hidden));
    assert_eq!(state.article_saved_count(), 1);
    load_history(&mut state, article("history-id", URL));
    state.selected_item = Some("history-id".into());
    load_event(&mut state);
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime.click("history-event-row-event-article-id");
    runtime.frame(0.0);
    let selected = runtime
        .state
        .selected_event_article()
        .expect("event detail selection");
    assert_eq!(selected.id, "event-article-id");
    assert!(
        runtime
            .state
            .article_action_active(selected, ReadingStatus::Saved)
    );
    assert!(
        runtime
            .state
            .article_action_active(selected, ReadingStatus::Read)
    );
    assert!(
        runtime
            .state
            .article_action_active(selected, ReadingStatus::Hidden)
    );
    runtime.click("detail-reading-save");
    runtime.frame(0.0);
    assert_eq!(runtime.state.article_saved_count(), 0);
    let selected = runtime.state.selected_event_article().unwrap();
    assert!(
        runtime
            .state
            .article_action_active(selected, ReadingStatus::Read)
    );
    assert!(
        runtime
            .state
            .article_action_active(selected, ReadingStatus::Hidden)
    );
}

#[test]
fn reading_list_selects_distinct_urls_when_service_reuses_an_id() {
    use rune::{Env, Runtime};

    let mut state = State::default();
    let first = article("reused-id", URL);
    let second = article("reused-id", "https://articles.example/other");
    load_feed(&mut state, ENDPOINT, vec![first.clone()]);
    assert!(state.set_article_reading_status(&first, ReadingStatus::Saved));
    load_feed(&mut state, ENDPOINT, vec![]);
    load_feed(&mut state, ENDPOINT, vec![second.clone()]);
    assert!(state.set_article_reading_status(&second, ReadingStatus::Saved));
    state.set_workspace(Workspace::ReadingList);
    let rows = crate::ui::filtered_items_for_state(&state);
    assert_eq!(rows.len(), 2);
    assert_ne!(rows[0].id, rows[1].id);
    let choices: Vec<_> = rows
        .iter()
        .map(|item| (item.id.clone(), item.url.clone()))
        .collect();
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    for (id, url) in choices {
        runtime.click(&format!("item-{id}"));
        runtime.frame(0.0);
        assert_eq!(runtime.state.selected_item.as_deref(), Some(id.as_str()));
        let selected = crate::ui::filtered_items_for_state(&runtime.state)
            .into_iter()
            .find(|item| item.id == id)
            .unwrap();
        assert_eq!(selected.url, url);
        assert!(runtime.find("article-detail-content").is_some());
    }
}

#[test]
fn identical_service_ids_and_different_endpoints_do_not_share_reading_state() {
    let mut state = State::default();
    load_feed(&mut state, ENDPOINT, vec![article("same-id", URL)]);
    let first = state.feed_items[0].clone();
    let captured_scope = state.reading_scope.clone();
    assert!(state.set_article_reading_status(&first, ReadingStatus::Saved));

    let other = article("same-id", "https://articles.example/other");
    assert_eq!(state.article_reading_status(&other), ReadingStatus::Unread);
    let changed = other.clone();
    state.begin_remote_refresh_with(move |_| Ok(vec![changed]));
    wait_for_result(&mut state);
    assert!(matches!(state.status, FeedStatus::RemoteError(_)));
    assert_eq!(state.feed_items[0], first);
    assert_eq!(
        state.article_reading_status(&state.feed_items[0]),
        ReadingStatus::Saved
    );
    load_feed(&mut state, "https://other.example", vec![first.clone()]);
    assert!(!state.toggle_article_reading_in_scope(&first, &captured_scope, ReadingStatus::Hidden));
    assert!(!state.article_action_active(&state.feed_items[0], ReadingStatus::Hidden));
    assert_eq!(
        state.article_reading_status(&state.feed_items[0]),
        ReadingStatus::Unread
    );
    load_feed(&mut state, ENDPOINT, vec![first]);
    assert_eq!(
        state.article_reading_status(&state.feed_items[0]),
        ReadingStatus::Saved
    );
}

#[test]
fn invalid_urls_and_legacy_id_records_cannot_supply_url_reading_state() {
    let mut state = State::default();
    load_feed(&mut state, ENDPOINT, vec![article("legacy-id", URL)]);
    let item = state.feed_items[0].clone();
    assert!(state.set_reading_status("legacy-id", ReadingStatus::Saved));
    assert_eq!(state.article_reading_status(&item), ReadingStatus::Unread);
    let invalid = article("legacy-id", "not a URL");
    assert!(!state.set_article_reading_status(&invalid, ReadingStatus::Saved));
    assert_eq!(
        state.article_reading_status(&invalid),
        ReadingStatus::Unread
    );
    assert_eq!(state.article_reading_status(&item), ReadingStatus::Unread);
}

fn poll_until(state: &mut State, condition: impl Fn(&State) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        state.poll_reader_identity();
        if condition(state) {
            return;
        }
        assert!(Instant::now() < deadline, "reading writer timed out");
        thread::sleep(Duration::from_millis(2));
    }
}

fn stop_writer(state: &mut State) {
    state.stop_reader_identity();
    let report =
        siftivra_user_store::reap_deferred_reading_writer(Instant::now() + Duration::from_secs(5))
            .expect("owned reading writer");
    assert_eq!(
        report.outcome,
        siftivra_user_store::ReadingWriterReap::Reaped
    );
}

fn exercise_unknown_commit(state: &mut State, item: &FeedItem, profile: &std::path::Path) {
    use crate::state::{PendingQuitState, on_quit_request_with_reason};
    use rune::{Env, QuitReason, QuitResponse, Runtime, Tx};

    let db =
        rusqlite::Connection::open(profile.join(siftivra_user_store::READING_DB_FILE)).unwrap();
    db.execute_batch(
        "CREATE TABLE test_parent (id INTEGER PRIMARY KEY);
         CREATE TABLE test_child (id INTEGER REFERENCES test_parent(id) DEFERRABLE INITIALLY DEFERRED);
         CREATE TRIGGER reject_commit AFTER INSERT ON receipts
         BEGIN INSERT INTO test_child VALUES (1); END;",
    ).unwrap();
    state.reader_identity.error = None;
    assert!(state.set_article_reading_status(item, ReadingStatus::Hidden));
    poll_until(state, State::reader_has_uncertain_write);
    assert!(!state.article_action_active(item, ReadingStatus::Hidden));
    assert_eq!(
        on_quit_request_with_reason(state, QuitReason::User, &mut Tx::default()),
        QuitResponse::Defer
    );
    assert!(matches!(
        state.pending_quit,
        PendingQuitState::DecisionRequired { .. }
    ));
    assert!(state.cancel_pending_quit());
    state.poll_pending_quit();
    db.execute_batch("DROP TRIGGER reject_commit; DROP TABLE test_child; DROP TABLE test_parent;")
        .unwrap();
    let before: i64 = db
        .query_row("SELECT count(*) FROM receipts", [], |row| row.get(0))
        .unwrap();
    // A normal action must never retry a different operation for this article.
    assert!(!state.set_article_reading_status(item, ReadingStatus::Saved));
    assert!(state.reader_has_uncertain_write());
    assert!(!state.article_action_active(item, ReadingStatus::Hidden));
    let unchanged: i64 = db
        .query_row("SELECT count(*) FROM receipts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(unchanged, before);
    let original_scope = state.reading_scope.clone();
    let original_node = state.remote_feed_node.clone();
    load_feed(state, "https://other.example", vec![item.clone()]);
    let other_node =
        siftivra_api::RemoteNodeIdentity::new("https://other.example", "synthetic-node").unwrap();
    state.use_reading_scope(crate::state::node_reading_scope(&other_node));
    state.remote_feed_node = Some(other_node);
    let mut runtime = Runtime::new(
        std::mem::take(state),
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    assert!(runtime.find("retry-url-reading").is_some());
    runtime.click("retry-url-reading");
    runtime.frame(0.0);
    *state = runtime.state;
    poll_until(state, |state| !state.reader_has_unconfirmed_write());
    assert!(!state.article_action_active(item, ReadingStatus::Hidden));
    state.use_reading_scope(original_scope);
    state.remote_feed_node = original_node;
    poll_until(state, |state| {
        state.article_action_active(item, ReadingStatus::Hidden)
    });
    let after: i64 = db
        .query_row("SELECT count(*) FROM receipts", [], |row| row.get(0))
        .unwrap();
    assert_eq!(after, before + 1);
    assert!(!state.reader_has_uncertain_write());
}

fn exercise_persistent_writer(create: bool, profile: PathBuf) {
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let node = siftivra_api::RemoteNodeIdentity::new(ENDPOINT, "synthetic-node").unwrap();
    state.use_reading_scope(crate::state::node_reading_scope(&node));
    state.remote_feed_node = Some(node);
    if !create {
        state.set_workspace(Workspace::ReadingList);
        poll_until(&mut state, |state| {
            crate::ui::filtered_items_for_state(state)
                .iter()
                .any(|item| item.url == URL)
        });
        let saved = crate::ui::filtered_items_for_state(&state);
        let item = saved.iter().find(|item| item.url == URL).unwrap();
        assert!(state.article_action_active(item, ReadingStatus::Saved));
        assert!(state.article_action_active(item, ReadingStatus::Read));
        assert!(state.article_action_active(item, ReadingStatus::Hidden));
        assert_eq!(state.article_saved_count(), 1);
        state.set_workspace(Workspace::Hidden);
        poll_until(&mut state, |state| {
            crate::ui::filtered_items_for_state(state)
                .iter()
                .any(|item| item.url == URL)
        });
        let hidden = crate::ui::filtered_items_for_state(&state);
        assert_eq!(hidden.len(), 1);
        assert_eq!(hidden[0].url, URL);

        load_feed(&mut state, ENDPOINT, vec![article("new-feed-id", URL)]);
        state.use_reading_scope(crate::state::node_reading_scope(
            state.remote_feed_node.as_ref().unwrap(),
        ));
        state.set_workspace(Workspace::ReadingList);
        poll_until(&mut state, |state| {
            crate::ui::filtered_items_for_state(state)
                .iter()
                .any(|item| item.url == URL && item.title == "Synthetic article")
        });
        stop_writer(&mut state);
        return;
    }
    load_feed(&mut state, ENDPOINT, vec![article("feed-id", URL)]);
    state.use_reading_scope(crate::state::node_reading_scope(
        state.remote_feed_node.as_ref().unwrap(),
    ));
    let item = state.feed_items[0].clone();
    {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            state.poll_reader_identity();
            if state.set_article_reading_status(&item, ReadingStatus::Saved) {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "initial reading state did not load"
            );
            thread::sleep(Duration::from_millis(2));
        }
        poll_until(&mut state, |state| {
            state.article_action_active(&item, ReadingStatus::Saved)
        });
        let blocker =
            rusqlite::Connection::open(profile.join(siftivra_user_store::READING_DB_FILE)).unwrap();
        blocker.execute_batch("BEGIN IMMEDIATE").unwrap();
        state.reader_identity.error = None;
        assert!(state.set_article_reading_status(&item, ReadingStatus::Read));
        poll_until(&mut state, |state| state.reader_identity.error.is_some());
        assert!(!state.article_action_active(&item, ReadingStatus::Read));
        assert!(state.article_action_active(&item, ReadingStatus::Saved));
        blocker.execute_batch("ROLLBACK").unwrap();
        drop(blocker);
        assert!(state.set_article_reading_status(&item, ReadingStatus::Read));
        poll_until(&mut state, |state| {
            state.article_action_active(&item, ReadingStatus::Read)
        });
        exercise_unknown_commit(&mut state, &item, &profile);
    }
    stop_writer(&mut state);
}

#[test]
fn persistent_writer_failure_and_restart() {
    const CHILD: &str = "SIFTIVRA_TEST_READING_CHILD";
    if let Some(phase) = std::env::var_os(CHILD) {
        let profile = PathBuf::from(std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap());
        exercise_persistent_writer(phase == "create", profile);
        return;
    }
    let parent = TestDirectory::new("desktop-reading");
    let profile = parent.0.join("profile");
    for phase in ["create", "open"] {
        let mut child = Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "reading_identity_integration_tests::persistent_writer_failure_and_restart",
                "--nocapture",
            ])
            .env(CHILD, phase)
            .env("SIFTIVRA_READING_PROFILE_DIR", &profile);
        if phase == "create" {
            child.env("SIFTIVRA_READING_PROFILE_CREATE", "1");
        } else {
            child.env_remove("SIFTIVRA_READING_PROFILE_CREATE");
        }
        let output = child.output().unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            phase,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn explicit_ui_opt_in_merges_session_state_and_reopens() {
    use rune::{Env, Runtime};
    const CHILD: &str = "SIFTIVRA_TEST_READING_OPT_IN";
    if let Some(phase) = std::env::var_os(CHILD) {
        let mut state = State::default();
        state.reader_identity.start(Arc::new(|| {}));
        let node = siftivra_api::RemoteNodeIdentity::new(ENDPOINT, "synthetic-node").unwrap();
        state.use_reading_scope(crate::state::node_reading_scope(&node));
        state.remote_feed_node = Some(node);
        if phase == "enable" {
            poll_until(&mut state, State::reader_enable_available);
            load_feed(&mut state, ENDPOINT, vec![article("feed-id", URL)]);
            state.use_reading_scope(crate::state::node_reading_scope(
                state.remote_feed_node.as_ref().unwrap(),
            ));
            let node = state.remote_feed_node.take().unwrap();
            let item = state.feed_items[0].clone();
            assert!(state.set_article_reading_status(&item, ReadingStatus::Saved));
            assert!(state.set_article_reading_status(&item, ReadingStatus::Read));
            poll_until(&mut state, State::reader_enable_available);
            let mut runtime = Runtime::new(
                state,
                crate::ui::view,
                (1920.0, 1080.0),
                Env::new(true, 1.0),
            );
            runtime.frame(0.0);
            assert!(runtime.find("enable-local-reading").is_some());
            runtime.click("enable-local-reading");
            runtime.frame(0.0);
            let mut state = runtime.state;
            poll_until(&mut state, State::reader_retry_available);
            assert!(state.reader_has_unconfirmed_write());
            state.remote_feed_node = Some(node);
            let mut runtime = Runtime::new(
                state,
                crate::ui::view,
                (1920.0, 1080.0),
                Env::new(true, 1.0),
            );
            runtime.frame(0.0);
            runtime.click("retry-url-reading");
            runtime.frame(0.0);
            let mut state = runtime.state;
            poll_until(&mut state, |state| !state.reader_has_unconfirmed_write());
            stop_writer(&mut state);
        } else {
            state.set_workspace(Workspace::ReadingList);
            poll_until(&mut state, |state| {
                crate::ui::filtered_items_for_state(state)
                    .iter()
                    .any(|item| item.url == URL)
            });
            let items = crate::ui::filtered_items_for_state(&state);
            let item = items.iter().find(|item| item.url == URL).unwrap();
            assert!(state.article_action_active(item, ReadingStatus::Saved));
            assert!(state.article_action_active(item, ReadingStatus::Read));
            stop_writer(&mut state);
        }
        return;
    }
    let parent = TestDirectory::new("desktop-opt-in");
    for phase in ["enable", "verify"] {
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "reading_identity_integration_tests::explicit_ui_opt_in_merges_session_state_and_reopens", "--nocapture"])
            .env(CHILD, phase)
            .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
            .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
            .output().unwrap();
        assert!(
            output.status.success(),
            "{}: {}",
            phase,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
