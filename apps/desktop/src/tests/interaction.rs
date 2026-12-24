use super::*;

#[test]
fn discover_scene_requires_explicit_base_url_and_keeps_default_state_offline() {
    let mut state = State::default();

    assert!(!discover_remote_sources_with_base_url(&mut state, None));
    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
}

#[test]
fn invalid_remote_opt_in_keeps_existing_feed_and_never_starts_worker() {
    let mut state = State::default();
    state.refresh_fixture();
    let previous = state.feed_items.clone();
    state.remote_base_url = TextEdit::new("file:///tmp/news");

    state.begin_remote_refresh();

    assert_eq!(
        state.status,
        FeedStatus::RemoteError("remote base URL must be an absolute HTTP(S) URL".into())
    );
    assert_eq!(state.feed_items, previous);
    assert!(state.remote_result.is_none());
}

#[test]
fn successful_fixture_result_replaces_items_and_sets_refreshed_status() {
    let previous = vec![sample_item("old")];
    let current = vec![sample_item("new")];
    let (items, status) = apply_fixture_result(&previous, Ok(current.clone()));

    assert_eq!(items, current);
    assert_eq!(status, FeedStatus::Refreshed);
}

#[test]
fn invalid_fixture_result_retains_items_and_sets_error_status() {
    let previous = vec![sample_item("old")];
    let (items, status) = apply_fixture_result(&previous, Err("invalid response".into()));

    assert_eq!(items, previous);
    assert_eq!(status, FeedStatus::Error("invalid response".into()));
}

#[test]
fn selected_source_filters_fixture_items() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, "rust-blog", "");

    assert_eq!(items.len(), 4);
    assert_eq!(visible.len(), 2);
    assert!(
        visible
            .iter()
            .all(|item| item.source_ids.contains("rust-blog"))
    );
}

#[test]
fn title_filter_matches_case_insensitively() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, ALL_SOURCES, "RELIABLE");

    assert_eq!(visible.len(), 1);
    assert_eq!(visible[0].id, "1");
}

#[test]
fn source_and_title_filters_keep_empty_results_visible() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, "rust-blog", "no matching title");

    assert!(visible.is_empty());
    assert_eq!(visible.len(), 0);
}

#[test]
fn keyboard_selection_moves_through_visible_items_and_clamps() {
    let items = load_fixture_items().expect("fixture should decode and reduce");
    let visible = filtered_items(&items, ALL_SOURCES, "");

    assert_eq!(
        next_selected_item(&visible, None, true).as_deref(),
        Some(visible[0].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[0].id.as_str()), true).as_deref(),
        Some(visible[1].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[0].id.as_str()), false).as_deref(),
        Some(visible[0].id.as_str())
    );
    assert_eq!(
        next_selected_item(&visible, Some(visible[3].id.as_str()), true).as_deref(),
        Some(visible[3].id.as_str())
    );
}

#[test]
fn keyboard_handler_updates_selection_and_clears_with_escape() {
    let mut state = State::default();
    state.refresh_fixture();
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("1"));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("2"));
    assert!(on_key(&mut state, &KeyEvent::from(Key::Escape), &mut tx));
    assert!(state.selected_item.is_none());
}

#[test]
fn enter_requests_the_selected_safe_external_url() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("1".to_owned());
    let mut tx = Tx::default();

    assert!(on_key(&mut state, &KeyEvent::from(Key::Enter), &mut tx));
    let requests = tx.take_cold(|cold| &mut cold.open_urls);
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].url,
        "https://example.test/articles/rust-offline"
    );
}

#[test]
fn safe_external_url_accepts_http_and_https_only() {
    assert_eq!(
        safe_external_url("https://example.test/articles/rust"),
        Some("https://example.test/articles/rust")
    );
    assert_eq!(
        safe_external_url("HTTP://example.test/articles/rust"),
        Some("HTTP://example.test/articles/rust")
    );
    for invalid in [
        "javascript:alert(1)",
        "file:///tmp/article",
        "https:///missing-host",
        "https://user@example.test/article",
        "https://example.test:bad/article",
        "https://example.test:/article",
        " https://example.test/article",
        "https://example.test/article\nnext",
    ] {
        assert_eq!(
            safe_external_url(invalid),
            None,
            "unexpectedly accepted {invalid:?}"
        );
    }
}

#[test]
fn focused_text_input_does_not_route_keys_to_feed_selection_or_external_links() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("1".to_owned());
    state.filter_text = TextEdit::new("中文 e\u{301} 日本語");
    state.filter_text.focused = true;
    let mut tx = Tx::default();

    for key in [Key::Up, Key::Down, Key::Enter, Key::Escape, Key::Tab] {
        assert!(!on_key(&mut state, &KeyEvent::from(key), &mut tx));
    }

    assert_eq!(state.selected_item.as_deref(), Some("1"));
    assert!(tx.take_cold(|cold| &mut cold.open_urls).is_empty());
    assert_eq!(state.filter_text.text, "中文 e\u{301} 日本語");
}

#[test]
fn text_input_unicode_selection_is_preserved_at_character_boundaries() {
    let mut edit = TextEdit::new("中文 e\u{301} 日本語");
    let text_len = edit.text.len();

    edit.set_selection(0, text_len);
    assert_eq!(edit.selected(), "中文 e\u{301} 日本語");

    edit.set_caret(text_len);
    edit.insert(" ✅");
    assert_eq!(edit.text, "中文 e\u{301} 日本語 ✅");
    assert!(edit.text.is_char_boundary(edit.anchor));
    assert!(edit.text.is_char_boundary(edit.focus));
}

#[test]
fn blurring_text_input_restores_global_keyboard_navigation() {
    let mut state = State::default();
    state.refresh_fixture();
    state.filter_text.focused = true;
    let mut tx = Tx::default();

    assert!(!on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert!(state.selected_item.is_none());

    state.filter_text.focused = false;
    assert!(on_key(&mut state, &KeyEvent::from(Key::Down), &mut tx));
    assert_eq!(state.selected_item.as_deref(), Some("1"));
}

#[test]
fn refresh_preserves_source_and_title_filter_state() {
    let mut state = State {
        selected_source: "rust-blog".to_owned(),
        filter_text: TextEdit::new("GUI"),
        ..State::default()
    };

    state.refresh_fixture();

    assert_eq!(state.selected_source, "rust-blog");
    assert_eq!(state.filter_text.text, "GUI");
    assert_eq!(
        filtered_items(
            &state.feed_items,
            &state.selected_source,
            &state.filter_text.text,
        )
        .len(),
        1
    );
}
