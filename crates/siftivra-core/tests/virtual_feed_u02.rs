use siftivra_core::virtual_feed::VirtualFeedWindow;

const ROW_HEIGHT: f64 = 72.0;
const VIEWPORT_HEIGHT: f64 = 640.0;
const OVERSCAN_ROWS: usize = 2;

fn assert_close(left: f64, right: f64) {
    assert!((left - right).abs() < 1e-7, "{left} != {right}");
}

#[test]
fn large_snapshots_keep_rendered_ranges_bounded() {
    for total_rows in [3_000, 10_000] {
        let content_height = total_rows as f64 * ROW_HEIGHT;
        let offsets = [0.0, ROW_HEIGHT * 1.5, content_height / 2.0, f64::MAX];

        for scroll_offset in offsets {
            let window = VirtualFeedWindow::new(
                total_rows,
                ROW_HEIGHT,
                VIEWPORT_HEIGHT,
                scroll_offset,
                OVERSCAN_ROWS,
            )
            .expect("fixed finite geometry should be accepted");
            let range = window.visible_range();
            let expected_max =
                (VIEWPORT_HEIGHT / ROW_HEIGHT).ceil() as usize + (OVERSCAN_ROWS * 2) + 1;

            assert!(range.start < range.end);
            assert!(range.end <= total_rows);
            assert!(range.len() <= expected_max, "range={range:?}");
            assert_close(
                window.restore_anchor(window.anchor().expect("non-empty snapshot")),
                window.normalized_scroll_offset(),
            );
        }
    }

    println!("virtual rows: 3000 and 10000; bounded ranges and anchor round trips passed");
}

#[test]
fn snapshot_insert_filter_and_delete_keep_offsets_in_bounds() {
    let initial = VirtualFeedWindow::new(10_000, ROW_HEIGHT, VIEWPORT_HEIGHT, 360_123.0, 2)
        .expect("initial snapshot");
    let anchor = initial.anchor().expect("initial snapshot has an anchor");

    let inserted = VirtualFeedWindow::new(10_001, ROW_HEIGHT, VIEWPORT_HEIGHT, 0.0, 2)
        .expect("inserted snapshot");
    assert_close(
        inserted.restore_anchor(anchor),
        initial.normalized_scroll_offset(),
    );
    assert!(inserted.row_key(10_000).is_some());

    let filtered = VirtualFeedWindow::new(3_000, ROW_HEIGHT, VIEWPORT_HEIGHT, 0.0, 2)
        .expect("filtered snapshot");
    let filtered_offset = filtered.restore_anchor(anchor);
    assert!(filtered_offset <= filtered.content_height() - filtered.viewport_height());
    assert!(filtered.row_key(3_000).is_none());

    let deleted = VirtualFeedWindow::new(0, ROW_HEIGHT, VIEWPORT_HEIGHT, filtered_offset, 2)
        .expect("empty snapshot");
    assert_eq!(deleted.restore_anchor(anchor), 0.0);
    assert!(deleted.visible_range().is_empty());

    println!("snapshot updates: insert=10001, filter=3000, delete=0; bounds passed");
}
