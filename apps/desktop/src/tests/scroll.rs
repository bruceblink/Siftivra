use super::*;

#[test]
fn default_state_has_no_remote_work_pending() {
    let state = State::default();

    assert_eq!(state.status, FeedStatus::Idle);
    assert!(state.remote_result.is_none());
}

#[test]
fn feed_scroll_records_a_clamped_virtual_anchor() {
    let mut state = State::default();

    state.record_feed_scroll(100, 99_999.0, 100.0, "all|");

    assert_eq!(state.feed_scroll_offset, 10_300.0);
    let anchor = state.feed_scroll_anchor.expect("non-empty feed has anchor");
    assert_eq!(anchor.row.index(), 99);
    assert_eq!(anchor.intra_row_offset, 4.0);
}

#[test]
fn feed_scroll_scope_change_resets_old_anchor_and_empty_rows() {
    let mut state = State::default();
    state.record_feed_scroll(100, 1_000.0, 100.0, "all|");
    assert!(state.feed_scroll_anchor.is_some());

    state.record_feed_scroll(0, 1_000.0, f64::NAN, "rust-blog|GUI");

    assert_eq!(state.feed_scroll_offset, 0.0);
    assert!(state.feed_scroll_anchor.is_none());
    assert_eq!(state.feed_scroll_scope, "rust-blog|GUI");
}

fn virtual_feed_items(count: usize) -> Vec<FeedItem> {
    (0..count)
        .map(|index| {
            FeedItem::new(
                format!("item-{index}"),
                format!("Synthetic article {index}"),
                format!("https://example.test/articles/{index}"),
                "2026-12-23T00:00:00Z",
                if index % 2 == 0 {
                    "rust-blog"
                } else {
                    "hackernews"
                },
            )
        })
        .collect()
}

#[test]
fn filtered_scroll_keeps_a_surviving_article_anchor_after_index_shift() {
    let items = virtual_feed_items(10_000);
    let mut state = State::default();
    let offset = 25.0 * crate::state::FEED_ROW_HEIGHT + 17.0;

    state.record_feed_scroll_for_items(&items, offset, 200.0, "Feed|all|");
    assert_eq!(
        state.feed_scroll_anchor_id.as_deref(),
        Some("item-25"),
        "the first capture must bind the numeric anchor to an article ID"
    );

    let filtered = items.iter().skip(10).cloned().collect::<Vec<_>>();
    state.record_feed_scroll_for_items(&filtered, 0.0, 200.0, "Feed|all|article");

    let anchor = state
        .feed_scroll_anchor
        .expect("filtered results keep a valid anchor");
    assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("item-25"));
    assert_eq!(anchor.row.index(), 15);
    assert_eq!(
        state.feed_scroll_offset,
        15.0 * crate::state::FEED_ROW_HEIGHT + 17.0
    );
}

#[test]
fn feed_refresh_uses_article_id_then_deterministic_index_fallback() {
    let initial = virtual_feed_items(10_000);
    let mut state = State {
        feed_items: initial.clone(),
        ..State::default()
    };
    let offset = 25.0 * crate::state::FEED_ROW_HEIGHT + 17.0;
    state.record_feed_scroll_for_items(&initial, offset, 200.0, "Feed|all|");

    let mut reordered = initial.clone();
    let item = reordered.remove(25);
    reordered.insert(60, item);
    state.feed_items = reordered;
    state.restore_feed_scroll_after_items_change();
    assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("item-25"));
    assert_eq!(
        state
            .feed_scroll_anchor
            .expect("reordered anchor")
            .row
            .index(),
        60
    );

    state.feed_items.retain(|item| item.id != "item-25");
    state.restore_feed_scroll_after_items_change();
    assert_eq!(state.feed_scroll_anchor_id.as_deref(), Some("item-61"));
    assert_eq!(
        state
            .feed_scroll_anchor
            .expect("fallback anchor")
            .row
            .index(),
        60
    );
}

#[test]
fn ten_thousand_filtered_rows_keep_virtual_render_range_bounded() {
    use siftivra_core::virtual_feed::VirtualFeedWindow;

    let window = VirtualFeedWindow::new(
        10_000,
        crate::state::FEED_ROW_HEIGHT,
        640.0,
        400_000.0,
        crate::state::FEED_OVERSCAN_ROWS,
    )
    .expect("large fixture must produce a finite virtual window");
    let range = window.visible_range();

    assert!(range.start < range.end);
    assert!(range.end <= 10_000);
    assert!(
        range.len() <= 13,
        "virtual rendering must not materialize all rows: {range:?}"
    );
}
