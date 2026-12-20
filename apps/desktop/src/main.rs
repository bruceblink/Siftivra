//! Offline Rune capability probe with an explicit remote opt-in path.
#![forbid(unsafe_code)]
// Apple ld 27106.1 emits a linker_messages false positive for the large Rune
// debug image while retaining valid DWARF and compact-unwind data. Keep normal
// panic unwinding and debug information; suppress only this macOS diagnostic.
#![cfg_attr(target_os = "macos", allow(linker_messages))]

mod feed;
pub mod reading_persistence;
mod reading_persistence_worker;
mod reading_ui;
mod state;
mod ui;

#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod reading_persistence_tests;
#[cfg(test)]
mod reading_persistence_worker_tests;
#[cfg(test)]
mod reading_tests;
#[cfg(test)]
mod tests;

use rune::AppSpec;
use state::{
    State, discover_remote_sources_scene, history_scene, poll, refresh_remote_scene, setup,
};
use ui::{on_key, view};

pub use feed::load_remote_items;

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[
            ("refreshed", State::refresh_fixture),
            ("remote", refresh_remote_scene),
            ("discover", discover_remote_sources_scene),
            ("history", history_scene),
        ],
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::new("Siftivra · prototype", (720.0, 480.0), State::default, view)
    });
}
