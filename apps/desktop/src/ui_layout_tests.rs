use super::{ResponsiveLayout, responsive_layout, status_notice_label};
use crate::feed::FeedStatus;
use crate::{COMPACT_BREAKPOINT, WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};

#[test]
fn responsive_thresholds_match_the_compact_breakpoint() {
    assert_eq!(
        responsive_layout(COMPACT_BREAKPOINT.0, COMPACT_BREAKPOINT.1),
        ResponsiveLayout {
            compact_width: false,
            compact_height: false,
        }
    );
    assert_eq!(
        responsive_layout(COMPACT_BREAKPOINT.0 - 1.0, COMPACT_BREAKPOINT.1),
        ResponsiveLayout {
            compact_width: true,
            compact_height: false,
        }
    );
    assert_eq!(
        responsive_layout(COMPACT_BREAKPOINT.0, COMPACT_BREAKPOINT.1 - 1.0),
        ResponsiveLayout {
            compact_width: false,
            compact_height: true,
        }
    );
}

#[test]
fn native_minimum_is_inside_the_compact_layout() {
    assert_eq!(
        responsive_layout(WINDOW_MIN_SIZE.0, WINDOW_MIN_SIZE.1),
        ResponsiveLayout {
            compact_width: true,
            compact_height: true,
        }
    );
}

#[test]
fn initial_window_uses_the_full_workbench_layout() {
    assert_eq!(
        responsive_layout(WINDOW_INITIAL_SIZE.0, WINDOW_INITIAL_SIZE.1),
        ResponsiveLayout {
            compact_width: false,
            compact_height: false,
        }
    );
}

#[test]
fn status_notice_is_visible_for_loading_error_and_partial_states() {
    assert_eq!(
        status_notice_label(&FeedStatus::RemoteLoading).map(|(category, _)| category),
        Some("Loading")
    );
    assert_eq!(
        status_notice_label(&FeedStatus::RemoteError("offline".to_owned()))
            .map(|(category, _)| category),
        Some("Error")
    );
    assert_eq!(
        status_notice_label(&FeedStatus::RemoteDegraded(
            crate::remote_feed_result::RemoteDegradedState {
                items: Vec::new(),
                errors: Vec::new(),
                omitted_source_ids: vec!["source".to_owned()],
            },
        ))
        .map(|(category, _)| category),
        Some("Partial")
    );
    assert!(status_notice_label(&FeedStatus::RemoteRefreshed).is_none());
}
