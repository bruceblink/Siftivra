//! Offline Rune capability probe with an explicit remote opt-in path.
#![forbid(unsafe_code)]
// Apple ld 27106.1 emits a linker_messages false positive for the large Rune
// debug image while retaining valid DWARF and compact-unwind data. Keep normal
// panic unwinding and debug information; suppress only this macOS diagnostic.
#![cfg_attr(target_os = "macos", allow(linker_messages))]

mod briefing;
mod crawler_all_sources;
mod crawler_batch;
mod crawler_catalog;
mod crawler_fixture;
mod crawler_hackernews_discovery;
mod crawler_opt_in;
mod crawler_outcome;
mod crawler_projection;
mod crawler_worker;
mod design_system;
mod display_time;
mod feed;
mod history_event;
mod history_event_state;
mod history_persistence;
mod history_persistence_worker;
mod history_state;
#[cfg(test)]
mod key_provider;
mod persistence_lifecycle;
mod persistence_session;
pub mod reading_persistence;
mod reading_persistence_worker;
mod reading_ui;
mod remote_feed_result;
mod state;
mod ui;
mod ui_gallery;
mod ui_geometry;
mod ui_kit;
mod window_geometry;

#[cfg(test)]
mod history_persistence_worker_tests;
#[cfg(test)]
mod history_scope_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod persistence_lifecycle_tests;
#[cfg(test)]
mod reading_identity_integration_tests;
#[cfg(test)]
mod reading_persistence_outbox_worker_tests;
#[cfg(test)]
mod reading_persistence_recovery_tests;
#[cfg(test)]
mod reading_persistence_tests;
#[cfg(test)]
mod reading_persistence_worker_shutdown_tests;
#[cfg(test)]
mod reading_persistence_worker_tests;
#[cfg(test)]
mod reading_tests;
#[cfg(test)]
mod remote_feed_tests;
#[cfg(test)]
mod remote_transport_tests;
#[cfg(test)]
mod s2p3_subprocess_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod theme_tests;
#[cfg(test)]
mod window_tests;

use crawler_all_sources::all_sources_scene;
use crawler_opt_in::crawler_opt_in_fixture_scene;
use history_state::history_fixture_scene;
use rune::AppSpec;
use state::{
    State, discover_remote_sources_scene, history_scene, on_quit_cleanup,
    on_quit_request_with_reason, on_window_close, poll, refresh_remote_scene, setup,
};
use ui::{gallery_scene, on_key, view};

pub use feed::load_remote_items;

/// Minimum content size that keeps the native desktop window usable.
///
/// Rune applies this bound to native resizing. The compact layout remains
/// available above this bound so a real window can transition before reaching
/// the minimum size.
pub(crate) const WINDOW_MIN_SIZE: (f32, f32) = (960.0, 640.0);
/// Content size below which the desktop layout stacks the detail rail and
/// wraps the toolbar controls into a compact, scrollable arrangement.
pub(crate) const COMPACT_BREAKPOINT: (f32, f32) = (1200.0, 820.0);
/// Fallback content size when the window system reports no usable display.
pub(crate) const WINDOW_INITIAL_SIZE: (f32, f32) = (1600.0, 989.0);

fn main() {
    // Prepare explicitly requested local input before starting Rune's UI loop.
    let initial_state = State::initial();
    if let Err(error) = rune::set_app_icon(include_bytes!("../assets/siftivra-icon.png").as_slice())
    {
        eprintln!("could not set Siftivra application icon: {error}");
    }
    // Rune applies a named scene after init and before setup. Legacy scenes
    // explicitly return to their original workspace.
    macro_rules! legacy_scene {
        ($scene:expr) => {
            |state: &mut State| {
                state.briefing_open = false;
                ($scene)(state);
            }
        };
    }
    let spec = AppSpec::<State> {
        scenes: &[
            ("briefing", State::briefing_scene),
            ("briefing-following", State::briefing_following_scene),
            ("briefing-correction", State::briefing_correction_scene),
            ("briefing-evidence", State::briefing_evidence_scene),
            ("briefing-trend", State::briefing_trend_scene),
            ("refreshed", legacy_scene!(State::refresh_fixture)),
            ("settings", legacy_scene!(State::settings_scene)),
            ("account", legacy_scene!(State::account_scene)),
            (
                "discover-fixture",
                legacy_scene!(State::discover_fixture_scene),
            ),
            ("remote", legacy_scene!(refresh_remote_scene)),
            #[cfg(feature = "native-perf")]
            ("remote-light", legacy_scene!(state::remote_light_scene)),
            ("discover", legacy_scene!(discover_remote_sources_scene)),
            ("history", legacy_scene!(history_scene)),
            ("history-fixture", legacy_scene!(history_fixture_scene)),
            ("light", legacy_scene!(State::light_scene)),
            ("reading-list", legacy_scene!(State::reading_list_scene)),
            ("hidden", legacy_scene!(State::hidden_scene)),
            ("mixed-language", legacy_scene!(State::mixed_language_scene)),
            ("stale-fixture", legacy_scene!(State::stale_fixture_scene)),
            ("crawler-all-sources", legacy_scene!(all_sources_scene)),
            (
                "crawler-hackernews-discovery",
                legacy_scene!(crawler_hackernews_discovery::scene),
            ),
            (
                "crawler-opt-in-fixture",
                legacy_scene!(crawler_opt_in_fixture_scene),
            ),
            ("ui-gallery", legacy_scene!(gallery_scene)),
        ],
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        min_size: Some(WINDOW_MIN_SIZE),
        ..AppSpec::new(
            "Siftivra · prototype",
            WINDOW_INITIAL_SIZE,
            State::default,
            view,
        )
    };
    rune::run_windows(move |displays| {
        let mut spec = spec;
        spec.size = window_geometry::initial_size(displays);
        let app = rune::App::new(spec).with_state(initial_state);
        #[cfg(feature = "native-perf")]
        let app = match State::native_performance_state() {
            Ok(Some(state)) => app.with_state(state),
            Ok(None) => app,
            Err(error) => {
                eprintln!("S3 native fixture could not be loaded: {error}");
                std::process::exit(2);
            }
        };
        let app = app
            .on_quit_request_with_reason(on_quit_request_with_reason)
            .on_close(on_window_close)
            .on_quit_cleanup(std::time::Duration::from_secs(2), on_quit_cleanup)
            .centered();
        vec![rune::WindowSpec::from_app("main", app)]
    });
}
