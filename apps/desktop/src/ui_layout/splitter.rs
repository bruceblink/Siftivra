use crate::design_system::ThemeTokens;
use crate::state::State;
use crate::ui_geometry::{
    PanelWidths, ResponsiveGeometry, SPLITTER_HIT_WIDTH, SplitPanel, WORKSPACE_GAP,
};
use rune::{Cursor, El, Key, KeyEvent, Orientation, Phase, col};

const KEY_STEP: f32 = 16.0;

fn displayed_width(panel: SplitPanel, geometry: ResponsiveGeometry) -> f32 {
    match panel {
        SplitPanel::Sidebar => geometry.sidebar_width,
        SplitPanel::Feed => geometry.feed_width,
    }
}

fn resize(state: &mut State, panel: SplitPanel, width: f32, window: f32, sidebar: f32) {
    let (min, max) = PanelWidths::bounds(panel, window, sidebar);
    state.panel_widths.set(panel, Some(width.clamp(min, max)));
}

fn keyboard_resize(
    state: &mut State,
    event: &KeyEvent,
    panel: SplitPanel,
    geometry: ResponsiveGeometry,
    window: f32,
) -> bool {
    let current = displayed_width(panel, geometry);
    let (min, max) = PanelWidths::bounds(panel, window, geometry.sidebar_width);
    let target = match event.key {
        Key::Left => current - KEY_STEP,
        Key::Right => current + KEY_STEP,
        Key::Home => min,
        Key::End => max,
        _ => return false,
    };
    resize(state, panel, target, window, geometry.sidebar_width);
    true
}

/// The hit area is wider than the visible rule. Drag displacement is measured
/// from the press in window coordinates, so moving the rule cannot accumulate error.
pub(super) fn handle(
    panel: SplitPanel,
    _state: &State,
    theme: ThemeTokens,
    geometry: ResponsiveGeometry,
    window: f32,
) -> El {
    let (key, label) = match panel {
        SplitPanel::Sidebar => ("sidebar-divider", "Resize sidebar"),
        SplitPanel::Feed => ("workspace-divider", "Resize article list"),
    };
    let hit_width = if panel == SplitPanel::Feed {
        WORKSPACE_GAP
    } else {
        SPLITTER_HIT_WIDTH
    };
    let surface = col()
        .key(key)
        .w(hit_width)
        .min_w(hit_width)
        .shrink()
        .h_full()
        .center()
        .fill(theme.bg)
        .hit()
        .cursor(Cursor::ResizeEw)
        .role("separator")
        .label(label)
        .orientation(Orientation::Vertical)
        .help("Drag or use Left and Right to resize. Home and End set the limits.")
        .focusable(true)
        .tab_always(true)
        .focus_ring(2.0, -2.0, theme.focus)
        .chain_on_key(move |state: &mut State, event, _| {
            keyboard_resize(state, event, panel, geometry, window)
        })
        .on_drag(move |state: &mut State, drag, _| match drag.phase {
            Phase::Down => {
                drag.data_rect[0] = displayed_width(panel, geometry);
                drag.data_rect[1] = state.panel_widths.preference(panel).unwrap_or(-1.0);
            }
            Phase::Up if drag.cancelled() => {
                let previous = (drag.data_rect[1] >= 0.0).then_some(drag.data_rect[1]);
                state.panel_widths.set(panel, previous);
            }
            Phase::Move | Phase::Up => {
                resize(
                    state,
                    panel,
                    drag.data_rect[0] + drag.dx,
                    window,
                    geometry.sidebar_width,
                );
            }
        });
    if panel == SplitPanel::Feed {
        surface.child(
            col()
                .key("workspace-divider-line")
                .w(1.0)
                .h_full()
                .fill(theme.separator)
                .a11y_hidden(),
        )
    } else {
        // The sidebar already draws its right edge.
        surface
    }
}

#[cfg(test)]
#[path = "splitter_tests.rs"]
mod tests;
