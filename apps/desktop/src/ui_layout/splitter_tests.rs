use crate::design_system::{Appearance, ThemeTokens};
use crate::state::State;
use crate::state::Workspace;
use crate::ui_geometry::{PanelWidths, SplitPanel, geometry_with_panels};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

fn runtime() -> Runtime<State> {
    let mut runtime = Runtime::new(
        State::default(),
        crate::ui::view,
        (1600.0, 900.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime
}

fn rect(runtime: &Runtime<State>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .iter()
        .find(|element| element.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn key(runtime: &mut Runtime<State>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

fn drag(runtime: &mut Runtime<State>, x: f32, delta: f32) {
    runtime.pointer_down(x, 200.0);
    runtime.pointer_move(x + delta / 2.0, 200.0);
    runtime.frame(0.0);
    runtime.pointer_move(x + delta, 200.0);
    runtime.frame(0.0);
    runtime.pointer_up(x + delta, 200.0);
    runtime.frame(0.0);
}

#[test]
fn both_splitters_accept_edge_drags_without_accumulating_displacement() {
    let mut runtime = runtime();
    let original = rect(&runtime, "sidebar-divider");
    drag(&mut runtime, original[0] + 0.5, 60.0);
    let moved = rect(&runtime, "sidebar-divider");
    assert!((moved[0] - original[0] - 60.0).abs() < 1.0);
    drag(&mut runtime, moved[0] + moved[2] - 0.5, -30.0);
    assert!((rect(&runtime, "sidebar-divider")[0] - original[0] - 30.0).abs() < 1.0);

    let original = rect(&runtime, "workspace-divider");
    drag(&mut runtime, original[0] + 0.5, 80.0);
    let moved = rect(&runtime, "workspace-divider");
    assert!((moved[0] - original[0] - 80.0).abs() < 1.0);
    drag(&mut runtime, moved[0] + moved[2] - 0.5, -20.0);
    assert!((rect(&runtime, "workspace-divider")[0] - original[0] - 60.0).abs() < 1.0);
}

#[test]
fn visible_rule_is_centered_in_the_accessible_hit_area() {
    let mut runtime = runtime();
    for _ in 0..2 {
        let hit = rect(&runtime, "workspace-divider");
        let line = rect(&runtime, "workspace-divider-line");
        assert!((hit[2] - crate::ui_geometry::WORKSPACE_GAP).abs() < 0.01);
        assert!((line[2] - 1.0).abs() < 0.01);
        assert!((line[0] + line[2] / 2.0 - hit[0] - hit[2] / 2.0).abs() < 0.01);
        assert!((line[1] - hit[1]).abs() < 0.01);
        assert!((line[3] - hit[3]).abs() < 0.01);
        assert!(
            !runtime
                .elements()
                .iter()
                .find(|e| e.key.as_deref() == Some("workspace-divider-line"))
                .unwrap()
                .focusable
        );
        drag(&mut runtime, hit[0] + hit[2] / 2.0, -40.0);
        for _ in 0..60 {
            runtime.frame(1.0 / 60.0);
        }
    }
}

#[test]
fn splitter_hit_area_preserves_the_original_content_inset() {
    for width in [1200.0, 1600.0, 2400.0] {
        let mut runtime = Runtime::new(
            State::default(),
            crate::ui::view,
            (width, 900.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        let geometry = geometry_with_panels(width, 900.0, PanelWidths::default());
        assert!((rect(&runtime, "sidebar-divider")[0] - geometry.sidebar_width).abs() < 1.0);
        let feed = rect(&runtime, "feed-results-inset");
        assert!((feed[0] - geometry.sidebar_width - crate::ui_geometry::MAIN_PADDING).abs() < 1.0);
        assert!((feed[2] - geometry.feed_width).abs() < 1.0);
        let viewport = rect(&runtime, "feed-items");
        assert!(
            (viewport[0]
                - feed[0]
                - crate::ui_kit::CONTENT_INSET
                - 2.0 * crate::ui_kit::SECONDARY_INSET)
                .abs()
                < 1.0
        );
        assert!(
            (feed[0] + feed[2]
                - viewport[0]
                - viewport[2]
                - crate::ui_kit::CONTENT_INSET
                - 2.0 * crate::ui_kit::SECONDARY_INSET)
                .abs()
                < 1.0
        );
        assert_symmetric_results(&runtime);
    }
}

fn assert_symmetric_results(runtime: &Runtime<State>) {
    let sidebar = rect(runtime, "workspace-sidebar");
    let line = rect(runtime, "workspace-divider-line");
    let left = sidebar[0] + sidebar[2] - 0.5;
    let right = line[0] + line[2] / 2.0;
    for (key, inset) in [
        ("feed-time-toolbar", 32.0),
        ("feed-filters-toolbar", 32.0),
        ("feed-items", 40.0),
    ] {
        let bounds = rect(runtime, key);
        assert!((bounds[0] - left - inset).abs() < 1.0, "{key} left");
        assert!(
            (right - bounds[0] - bounds[2] - inset).abs() < 1.0,
            "{key} right"
        );
    }
}

#[test]
fn dragging_both_dividers_preserves_symmetric_result_edges() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        let state = State {
            appearance,
            ..State::default()
        };
        let mut runtime =
            Runtime::new(state, crate::ui::view, (1600.0, 900.0), Env::new(true, 1.0));
        runtime.frame(0.0);
        assert_symmetric_results(&runtime);
        let sidebar = rect(&runtime, "sidebar-divider");
        drag(&mut runtime, sidebar[0] + sidebar[2] / 2.0, 40.0);
        let feed = rect(&runtime, "workspace-divider");
        drag(&mut runtime, feed[0] + feed[2] / 2.0, -40.0);
        assert_symmetric_results(&runtime);
    }
}

#[test]
fn splitters_support_keyboard_limits_and_restore_after_resize() {
    let mut runtime = runtime();
    runtime.focus_by_role("separator", "Resize sidebar");
    key(&mut runtime, Key::Home);
    assert_eq!(
        geometry_with_panels(1600.0, 900.0, runtime.state.panel_widths).sidebar_width,
        172.0
    );
    key(&mut runtime, Key::End);
    let wide = geometry_with_panels(1600.0, 900.0, runtime.state.panel_widths);
    assert!(wide.sidebar_width > 200.0);
    key(&mut runtime, Key::Left);
    assert!(
        (geometry_with_panels(1600.0, 900.0, runtime.state.panel_widths).sidebar_width
            - (wide.sidebar_width - 16.0))
            .abs()
            < 0.01
    );
    runtime.focus_by_role("separator", "Resize article list");
    key(&mut runtime, Key::Home);
    assert_eq!(
        geometry_with_panels(1600.0, 900.0, runtime.state.panel_widths).feed_width,
        320.0
    );
    key(&mut runtime, Key::End);
    let preferences = runtime.state.panel_widths;
    let wide = geometry_with_panels(1600.0, 900.0, preferences);
    assert!(wide.detail_width >= 520.0);
    runtime.set_viewport((1000.0, 700.0), 1.0);
    for _ in 0..3 {
        runtime.frame(1.0 / 120.0);
    }
    assert!(
        !runtime
            .elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some("sidebar-divider"))
    );
    assert!(!runtime.elements().iter().any(|e| !e.exiting
        && e.role == "separator"
        && e.key.as_deref() == Some("workspace-divider")));
    runtime.set_viewport((1600.0, 900.0), 1.0);
    for _ in 0..3 {
        runtime.frame(1.0 / 120.0);
    }
    assert!(
        runtime
            .elements()
            .iter()
            .any(|e| !e.exiting && e.key.as_deref() == Some("sidebar-divider"))
    );
    assert!(runtime.elements().iter().any(|e| !e.exiting
        && e.role == "separator"
        && e.key.as_deref() == Some("workspace-divider")));
    assert_eq!(runtime.state.panel_widths, preferences);
    assert_eq!(geometry_with_panels(1600.0, 900.0, preferences), wide);
}

#[test]
fn wide_geometry_clamps_each_column_at_window_limits() {
    for width in [1200.0, 1280.0, 1600.0, 2400.0] {
        for requested in [0.0, 10_000.0] {
            let panels = PanelWidths {
                sidebar: Some(requested),
                feed: Some(requested),
            };
            let geometry = geometry_with_panels(width, 900.0, panels);
            assert!(geometry.sidebar_width >= 172.0);
            assert!(geometry.feed_width >= 320.0);
            assert!(geometry.detail_width >= 520.0);
        }
    }
    assert_eq!(
        PanelWidths::bounds(SplitPanel::Feed, 1200.0, 216.0).0,
        320.0
    );
}

#[test]
fn splitters_paint_the_workspace_background_in_both_themes() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        let theme = ThemeTokens::for_mode(appearance);
        let mut runtime = Runtime::new(
            State {
                appearance,
                ..State::default()
            },
            crate::ui::view,
            (1600.0, 900.0),
            Env::new(true, 1.0),
        );
        runtime.frame(0.0);
        for (key, label) in [
            ("sidebar-divider", "Resize sidebar"),
            ("workspace-divider", "Resize article list"),
        ] {
            let element = runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap();
            assert_eq!(element.fill, theme.bg);
            assert!(element.focusable);
            runtime.pointer_move(element.rect[0] + element.rect[2] / 2.0, 200.0);
            for _ in 0..12 {
                runtime.frame(1.0 / 60.0);
            }
            let hovered = runtime
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                .unwrap();
            assert_eq!(hovered.fill, theme.bg);
            assert_eq!(hovered.effective_fill, Some(theme.bg));
            runtime.focus_by_role("separator", label);
            assert!(
                runtime
                    .elements()
                    .iter()
                    .any(|e| e.key.as_deref() == Some(key) && e.focused && e.focus_visible)
            );
        }
    }
}

#[test]
fn summary_cards_share_theme_geometry_before_and_after_drag() {
    for width in [1200.0, 1600.0, 2400.0] {
        for workspace in [Workspace::Feed, Workspace::History] {
            let mut reference = None;
            for appearance in [Appearance::Dark, Appearance::Light] {
                let mut state = State {
                    appearance,
                    ..State::default()
                };
                state.set_workspace(workspace);
                let mut runtime =
                    Runtime::new(state, crate::ui::view, (width, 900.0), Env::new(true, 1.0));
                runtime.frame(0.0);
                let mut measurements = Vec::new();
                for moved in [false, true] {
                    if moved {
                        let divider = rect(&runtime, "workspace-divider");
                        drag(&mut runtime, divider[0] + divider[2] / 2.0, -40.0);
                        for _ in 0..60 {
                            runtime.frame(1.0 / 60.0);
                        }
                    }
                    for key in ["reading-summary", "source-summary"] {
                        let element = runtime
                            .elements()
                            .into_iter()
                            .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
                            .unwrap();
                        measurements.push((element.rect, element.inset));
                    }
                }
                if let Some(reference) = &reference {
                    assert_eq!(&measurements, reference, "{width} {workspace:?}");
                } else {
                    reference = Some(measurements);
                }
            }
        }
    }
}
