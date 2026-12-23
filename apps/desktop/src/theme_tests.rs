use std::sync::mpsc;
use std::time::Duration;

use rune::TextEdit;
use siftivra_core::reading::ReadingStatus;

use crate::design_system::Appearance;
use crate::feed::{FeedStatus, load_fixture_items};
use crate::state::State;

#[test]
fn appearance_toggle_preserves_feed_reading_and_pending_remote_state() {
    let mut state = State::default();
    state.refresh_fixture();
    state.selected_item = Some("fixture-rust-offline".to_owned());
    state.selected_source = "hackernews".to_owned();
    state.set_reading_status("fixture-rust-offline", ReadingStatus::Saved);
    state.remote_base_url = TextEdit::new("https://fixture.test");
    let feed_before = state.feed_items.clone();
    let remote_base_url = state.remote_base_url.text.clone();

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (done_tx, done_rx) = mpsc::channel();
    state.begin_remote_refresh_with(move |_| {
        started_tx.send(()).expect("theme test loader started");
        release_rx.recv().expect("theme test loader release");
        let result = load_fixture_items();
        done_tx.send(()).expect("theme test loader finished");
        result
    });
    started_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("theme test remote loader started");
    assert_eq!(state.status, FeedStatus::RemoteLoading);
    assert!(state.remote_result.is_some());

    for appearance in [Appearance::Light, Appearance::Dark] {
        state.toggle_appearance();
        assert_eq!(state.appearance, appearance);
        assert_eq!(state.feed_items, feed_before);
        assert_eq!(state.selected_item.as_deref(), Some("fixture-rust-offline"));
        assert_eq!(state.selected_source, "hackernews");
        assert_eq!(
            state.reading_status("fixture-rust-offline"),
            ReadingStatus::Saved
        );
        assert_eq!(state.remote_base_url.text, remote_base_url);
        assert_eq!(state.status, FeedStatus::RemoteLoading);
        assert!(state.remote_result.is_some());
    }

    state.cancel_remote_refresh();
    release_tx.send(()).expect("release theme test loader");
    done_rx
        .recv_timeout(Duration::from_secs(1))
        .expect("theme test loader finished");
}
