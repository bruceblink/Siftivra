use crate::state::{FeedTimeRange, State, Workspace};
use rune::{Env, Runtime};

fn rect(runtime: &Runtime<State>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && !element.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

#[test]
fn filter_menu_height_includes_gaps_and_keeps_the_scroll_bound() {
    let height = super::super::ui_feed_column::menu_height;
    assert_eq!(height(0), 0.0);
    assert_eq!(height(3), 118.0);
    assert_eq!(height(5), 180.0);
}

#[test]
fn optional_reading_action_shares_the_heading_row() {
    fn view(state: &State, _: &mut rune::Cx<State>) -> rune::El {
        let action = rune::el().key("test-reading-action").size(180.0, 36.0);
        super::toolbar(
            state,
            crate::design_system::ThemeTokens::for_mode(state.appearance),
            vec![action],
        )
    }
    for width in [320.0, 432.0, 720.0] {
        let mut runtime = Runtime::new(State::default(), view, (width, 200.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        let heading = rect(&runtime, "feed-time-heading");
        let action = rect(&runtime, "test-reading-action");
        let first = rect(&runtime, "feed-time-all");
        assert!((heading[1] - action[1]).abs() < 0.5);
        assert!((action[0] + action[2] - heading[0] - heading[2]).abs() < 0.5);
        assert!(
            (first[1] - heading[1] - heading[3] - crate::design_system::typography::CONTROL_GAP)
                .abs()
                < 0.5
        );
    }
}

#[test]
fn time_ranges_share_one_row_and_align_with_filters_at_supported_widths() {
    for width in [960.0, 1200.0, 1280.0, 1600.0, 2400.0] {
        let mut state = State::default();
        state.set_workspace(Workspace::Feed);
        let mut runtime = Runtime::new(
            state,
            super::super::view,
            (width, 820.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let controls = ["all", "day", "three-days", "week"]
            .map(|key| rect(&runtime, &format!("feed-time-{key}")));
        for control in controls {
            assert!((control[1] - controls[0][1]).abs() < 0.5, "{width}");
            assert!((control[2] - controls[0][2]).abs() < 0.5, "{width}");
        }
        for pair in controls.windows(2) {
            assert!(pair[0][0] + pair[0][2] <= pair[1][0]);
        }
        let toolbar = rect(&runtime, "feed-time-toolbar");
        let filters = rect(&runtime, "feed-filters-toolbar");
        assert!((controls[0][0] - toolbar[0]).abs() < 0.5);
        assert!((controls[3][0] + controls[3][2] - toolbar[0] - toolbar[2]).abs() < 0.5);
        assert!((toolbar[0] - filters[0]).abs() < 0.5);
        assert!((toolbar[2] - filters[2]).abs() < 0.5);
        runtime.click("feed-time-three-days");
        runtime.frame(0.0);
        assert_eq!(runtime.state.feed_time_range, FeedTimeRange::ThreeDays);
        assert!(!runtime.state.has_remote_work());
    }
}
