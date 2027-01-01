use rune::tok::TextStyle;
use rune::{Cx, El, Env, Runtime, row, text};

use crate::design_system::{Appearance, typography};
use crate::state::State;
use crate::ui_geometry::{PanelWidths, geometry_with_panels};

fn rect(runtime: &Runtime<State>, key: &str) -> [f32; 4] {
    runtime
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key) && !e.exiting)
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn natural_width(label: &'static str, style: TextStyle) -> f32 {
    struct Probe(&'static str, TextStyle);
    fn view(probe: &Probe, _: &mut Cx<Probe>) -> El {
        row().child(text(probe.0).key("probe").font(probe.1))
    }
    let mut runtime = Runtime::new(
        Probe(label, style),
        view,
        (1000.0, 100.0),
        Env::new(true, 1.0),
    );
    runtime.frame(0.0);
    runtime
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("probe"))
        .unwrap()
        .rect[2]
}

#[test]
fn narrow_sidebar_keeps_brand_and_briefing_labels_and_controls_visible() {
    for appearance in [Appearance::Light, Appearance::Dark] {
        for width in [720.0, 960.0, 1200.0, 1280.0, 1600.0, 1920.0] {
            let geometry = geometry_with_panels(width, 900.0, PanelWidths::default());
            let state = State {
                appearance,
                ..State::default()
            };
            let mut runtime =
                Runtime::new(state, crate::ui::view, (width, 900.0), Env::new(true, 1.0));
            runtime.frame(0.0);
            let brand = rect(&runtime, "sidebar-brand-title");
            let mark = rect(&runtime, "sidebar-brand-mark");
            let toggle = rect(&runtime, "theme-toggle");
            let briefing = rect(&runtime, "workspace-briefing-label");
            let brand_size = (geometry.sidebar_width * 0.08 + 6.0).clamp(20.0, 24.0);
            assert!(
                brand[2] + 1.0 >= natural_width("Siftivra", TextStyle::new(brand_size, 650.0)),
                "{width}: {brand:?}"
            );
            assert!(
                briefing[2] + 1.0 >= natural_width("Daily briefing", typography::ACTION),
                "{width}: {briefing:?}"
            );
            assert!(mark[0] + mark[2] <= brand[0] + 1.0);
            assert!(brand[0] + brand[2] <= toggle[0] + 1.0);
            assert!(toggle[0] + toggle[2] <= geometry.sidebar_width + 1.0);
            assert!((toggle[2] - typography::CONTROL_HEIGHT).abs() < 1.0);
        }
    }
}

#[test]
fn sidebar_preference_survives_compact_layout_and_respects_feed_minima() {
    let panels = PanelWidths {
        sidebar: Some(260.0),
        feed: Some(400.0),
    };
    let compact = geometry_with_panels(960.0, 700.0, panels);
    assert_eq!(compact.sidebar_width, 172.0);
    let wide = geometry_with_panels(1600.0, 900.0, panels);
    assert_eq!(wide.sidebar_width, 260.0);
    assert_eq!(wide.feed_width, 400.0);
    assert!(wide.detail_width >= 520.0);
}
