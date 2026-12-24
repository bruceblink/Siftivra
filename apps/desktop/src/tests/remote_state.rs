use super::*;

#[test]
fn remote_refresh_runs_off_ui_thread_and_replaces_feed_after_poll() {
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    state.begin_remote_refresh_with(|_| load_fixture_items());
    assert_eq!(state.status, FeedStatus::RemoteLoading);

    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert!(changed, "remote worker did not publish a result");
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items.len(), 4);
    assert!(
        state
            .source_options
            .iter()
            .any(|source| source.id == "hackernews")
    );
}

#[test]
fn late_remote_result_cannot_replace_newer_feed() {
    let (old_started_tx, old_started_rx) = mpsc::channel();
    let (old_release_tx, old_release_rx) = mpsc::channel();
    let (old_done_tx, old_done_rx) = mpsc::channel();
    let (new_done_tx, new_done_rx) = mpsc::channel();
    let old_item = sample_item("old-remote");
    let new_item = sample_item("new-remote");
    let mut state = State {
        remote_base_url: TextEdit::new("https://fixture.test"),
        ..State::default()
    };

    let old_item_for_loader = old_item.clone();
    state.begin_remote_refresh_with(move |_| {
        old_started_tx.send(()).expect("old loader start receiver");
        old_release_rx.recv().expect("old loader release signal");
        old_done_tx
            .send(())
            .expect("old loader completion receiver");
        Ok(vec![old_item_for_loader])
    });
    old_started_rx.recv().expect("old loader started");

    let new_item_for_loader = new_item.clone();
    state.begin_remote_refresh_with(move |_| {
        new_done_tx
            .send(())
            .expect("new loader completion receiver");
        Ok(vec![new_item_for_loader])
    });
    new_done_rx.recv().expect("new loader completed");

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::yield_now();
    }

    old_release_tx.send(()).expect("release old loader");
    old_done_rx.recv().expect("old loader completed");
    for _ in 0..100 {
        state.poll_remote();
        thread::yield_now();
    }

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.feed_items, vec![new_item]);
    assert_ne!(state.feed_items, vec![old_item]);
}

#[test]
fn selected_remote_source_is_used_for_batch_request() {
    let _fixture_lock = BATCH_FIXTURE_LOCK.lock().expect("batch fixture lock");
    let (base_url, worker) = start_batch_fixture("rust-blog");
    let mut state = State {
        remote_base_url: TextEdit::new(base_url),
        selected_source: "rust-blog".into(),
        ..State::default()
    };

    state.begin_remote_refresh();
    let mut changed = false;
    for _ in 0..100 {
        if state.poll_remote() {
            changed = true;
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(
        changed,
        "remote worker did not publish selected source result"
    );
    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    let request = String::from_utf8(worker.join().expect("batch fixture worker"))
        .expect("batch request is valid UTF-8");
    assert!(
        request.contains(r#""sources":["rust-blog"]"#),
        "unexpected request: {request}"
    );
}

#[test]
fn source_discovery_worker_updates_sources_without_replacing_feed() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous_items = state.feed_items.clone();
    state.begin_source_discovery_with(|_| {
        Ok(vec![SourceOption {
            id: "remote-source".into(),
            name: "Remote source".into(),
        }])
    });

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(state.status, FeedStatus::RemoteSourcesRefreshed);
    assert_eq!(state.feed_items, previous_items);
    assert_eq!(state.selected_source, "remote-source");
    assert_eq!(state.source_options.len(), 1);
}

#[test]
fn remote_refresh_preserves_selected_source_when_result_contains_it() {
    let mut state = State {
        selected_source: "hackernews".into(),
        ..State::default()
    };
    state.begin_remote_refresh_with(|_| load_fixture_items());

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.selected_source, "hackernews");
}

#[test]
fn remote_refresh_falls_back_to_all_sources_when_selection_disappears() {
    let mut state = State {
        selected_source: "missing-source".into(),
        ..State::default()
    };
    state.begin_remote_refresh_with(|_| load_fixture_items());

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }

    assert_eq!(state.status, FeedStatus::RemoteRefreshed);
    assert_eq!(state.selected_source, ALL_SOURCES);
}

#[test]
fn source_discovery_failure_keeps_existing_sources_and_feed() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous_items = state.feed_items.clone();
    let previous_sources = state.source_options.clone();
    state.begin_source_discovery_with(|_| Err("sources unavailable".into()));

    for _ in 0..100 {
        if state.poll_remote() {
            break;
        }
        thread::sleep(std::time::Duration::from_millis(10));
    }
    assert_eq!(
        state.status,
        FeedStatus::RemoteSourcesError("sources unavailable".into())
    );
    assert_eq!(state.feed_items, previous_items);
    assert_eq!(state.source_options, previous_sources);
}
