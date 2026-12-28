use rune::{Env, Runtime};
use siftivra_core::vnext::{CanonicalArticleUrl, ReadingDecision};
use siftivra_user_store::{ReadingCommand, ReadingScope, ReadingStore};
use uuid::Uuid;

use super::*;

fn seed_profile(path: &std::path::Path) {
    let mut store = ReadingStore::create(path).unwrap();
    let scope =
        ReadingScope::new(ENDPOINT, "synthetic-node", "local", "default", "latestnews").unwrap();
    for index in 0..101 {
        let url =
            CanonicalArticleUrl::parse(&format!("https://articles.example/page/{index}")).unwrap();
        let command = ReadingCommand::new(
            Uuid::from_u128(index + 1),
            scope.clone(),
            url,
            0,
            ReadingDecision::Saved(Some((index + 1) as u64)),
        )
        .unwrap();
        store.apply(&command).unwrap();
    }
    let hidden = ReadingCommand::new(
        Uuid::from_u128(102),
        scope,
        CanonicalArticleUrl::parse("https://articles.example/hidden").unwrap(),
        0,
        ReadingDecision::Hidden(Some(102)),
    )
    .unwrap();
    store.apply(&hidden).unwrap();
}

fn exercise_pagination(profile: &std::path::Path) {
    seed_profile(profile);
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let node = siftivra_api::RemoteNodeIdentity::new(ENDPOINT, "synthetic-node").unwrap();
    state.use_reading_scope(crate::state::node_reading_scope(&node));
    state.remote_feed_node = Some(node);
    state.set_workspace(Workspace::ReadingList);
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 100
    });
    assert!(state.reader_list_next_available());
    for _ in 0..100 {
        state.poll_reader_identity();
    }
    assert_eq!(crate::ui::filtered_items_for_state(&state).len(), 100);
    // Switching to another list before the worker accepts a queued page must
    // not consume the saved-list request.
    assert!(state.reader_list_next());
    state.set_workspace(Workspace::Hidden);
    // The independently seeded hidden entry proves the other page completed.
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 1
    });
    state.set_workspace(Workspace::ReadingList);
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 101
    });
    // Reopen the persistent profile to also exercise the original explicit
    // UI continuation path.
    stop_writer(&mut state);
    let mut state = State::default();
    state.reader_identity.start(Arc::new(|| {}));
    let node = siftivra_api::RemoteNodeIdentity::new(ENDPOINT, "synthetic-node").unwrap();
    state.use_reading_scope(crate::state::node_reading_scope(&node));
    state.remote_feed_node = Some(node);
    state.set_workspace(Workspace::ReadingList);
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 100
    });
    let mut runtime = Runtime::new(
        state,
        crate::ui::view,
        (1920.0, 1080.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    assert!(runtime.find("reading-list-next").is_some());
    runtime.click("reading-list-next");
    runtime.frame(0.0);
    let mut state = runtime.state;
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 101
    });
    let item = crate::ui::filtered_items_for_state(&state)[0].clone();
    assert!(state.toggle_article_reading(&item, ReadingStatus::Saved));
    poll_until(&mut state, |state| !state.reader_has_unconfirmed_write());
    assert_eq!(crate::ui::filtered_items_for_state(&state).len(), 100);
    assert_eq!(state.article_saved_count(), 100);
    stop_writer(&mut state);
}

#[test]
fn saved_list_requires_explicit_continue_and_reflects_changes() {
    const CHILD: &str = "SIFTIVRA_TEST_READING_PAGES";
    if std::env::var_os(CHILD).is_some() {
        exercise_pagination(std::path::Path::new(
            &std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap(),
        ));
        return;
    }
    let parent = TestDirectory::new("reading-pages");
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "reading_identity_integration_tests::pagination::saved_list_requires_explicit_continue_and_reflects_changes", "--nocapture"])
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

fn exercise_later_pagination(profile: &std::path::Path) {
    let mut store = ReadingStore::create(profile).unwrap();
    let scope =
        ReadingScope::new(ENDPOINT, "synthetic-node", "local", "default", "latestnews").unwrap();
    for index in 0..101_u64 {
        let url =
            CanonicalArticleUrl::parse(&format!("https://articles.example/later/{index}")).unwrap();
        store
            .apply(
                &ReadingCommand::new(
                    Uuid::new_v4(),
                    scope.clone(),
                    url.clone(),
                    0,
                    ReadingDecision::Later(Some(index + 1)),
                )
                .unwrap(),
            )
            .unwrap();
        if index == 100 {
            store
                .apply(
                    &ReadingCommand::new(
                        Uuid::new_v4(),
                        scope.clone(),
                        url,
                        1,
                        ReadingDecision::Saved(Some(index + 2)),
                    )
                    .unwrap(),
                )
                .unwrap();
        }
    }
    store
        .apply(
            &ReadingCommand::new(
                Uuid::new_v4(),
                scope,
                CanonicalArticleUrl::parse("https://articles.example/saved-only").unwrap(),
                0,
                ReadingDecision::Saved(Some(103)),
            )
            .unwrap(),
        )
        .unwrap();
    drop(store);

    let open = || {
        let mut state = State::default();
        state.reader_identity.start(Arc::new(|| {}));
        let node = siftivra_api::RemoteNodeIdentity::new(ENDPOINT, "synthetic-node").unwrap();
        state.use_reading_scope(crate::state::node_reading_scope(&node));
        state.remote_feed_node = Some(node);
        state.set_workspace(Workspace::Later);
        state
    };
    let mut state = open();
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 100
    });
    assert!(state.reader_list_next_available());
    let items = crate::ui::filtered_items_for_state(&state);
    assert_eq!(items[0].url, "https://articles.example/later/100");
    assert_eq!(items[99].url, "https://articles.example/later/1");
    assert!(state.reader_list_next());
    state.set_workspace(Workspace::ReadingList);
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 2
    });
    state.set_workspace(Workspace::Later);
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 101
    });
    assert!(!state.reader_list_next_available());
    let item = crate::ui::filtered_items_for_state(&state)[0].clone();
    assert!(state.article_action_active(&item, ReadingStatus::Saved));
    let scope = state.reading_scope.clone();
    assert!(state.toggle_article_later_in_scope(&item, &scope));
    poll_until(&mut state, |state| !state.reader_has_unconfirmed_write());
    assert_eq!(crate::ui::filtered_items_for_state(&state).len(), 100);
    state.set_workspace(Workspace::ReadingList);
    // A write receipt invalidates this article's cached state and scope lists.
    // Wait for the actual SQLite refresh before checking the independent flag.
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 2
    });
    assert!(state.article_action_active(&item, ReadingStatus::Saved));
    assert!(state.article_later_at(&item).is_none());
    assert_eq!(crate::ui::filtered_items_for_state(&state).len(), 2);
    stop_writer(&mut state);

    let mut state = open();
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 100
    });
    assert!(!state.reader_list_next_available());
    assert!(
        !crate::ui::filtered_items_for_state(&state)
            .iter()
            .any(|candidate| candidate.url == item.url)
    );
    state.set_workspace(Workspace::ReadingList);
    poll_until(&mut state, |state| {
        crate::ui::filtered_items_for_state(state).len() == 2
    });
    assert!(state.article_action_active(&item, ReadingStatus::Saved));
    stop_writer(&mut state);
}

#[test]
fn later_list_pages_persist_without_clearing_saved() {
    const CHILD: &str = "SIFTIVRA_TEST_LATER_PAGES";
    if std::env::var_os(CHILD).is_some() {
        exercise_later_pagination(std::path::Path::new(
            &std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").unwrap(),
        ));
        return;
    }
    let parent = TestDirectory::new("later-pages");
    let output = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "reading_identity_integration_tests::pagination::later_list_pages_persist_without_clearing_saved",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("SIFTIVRA_READING_PROFILE_DIR", parent.0.join("profile"))
        .env_remove("SIFTIVRA_READING_PROFILE_CREATE")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
