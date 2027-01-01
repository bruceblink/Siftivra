use crate::COMPACT_BREAKPOINT;

mod panels;
pub(crate) use panels::{PanelWidths, SPLITTER_HIT_WIDTH, SplitPanel};

const DETAIL_RAIL_MIN_WIDTH: f32 = 520.0;
pub(crate) const MIN_FEED_WIDTH: f32 = 320.0;
pub(crate) const MAIN_PADDING: f32 = 8.0;
pub(crate) const DETAIL_CONTENT_INSET: f32 = 16.0;
const SIDEBAR_COMPACT_MIN_WIDTH: f32 = 160.0;
const SIDEBAR_WIDE_MIN_WIDTH: f32 = 172.0;
const SIDEBAR_DEFAULT_MAX_WIDTH: f32 = 260.0;

/// A small fixed space for labels plus a modest share of the window width.
/// The default is continuous across the compact breakpoint; user preferences
/// are retained separately while the compact layout has no splitter.
fn default_sidebar_width(window_width: f32) -> f32 {
    if window_width < 960.0 {
        (124.0 + window_width * 0.05).clamp(SIDEBAR_COMPACT_MIN_WIDTH, SIDEBAR_WIDE_MIN_WIDTH)
    } else {
        (120.0 + window_width * 0.05).clamp(SIDEBAR_WIDE_MIN_WIDTH, SIDEBAR_DEFAULT_MAX_WIDTH)
    }
}
pub(crate) const WORKSPACE_HEADER_HEIGHT: f32 = 46.0;
pub(crate) const WORKSPACE_DIVIDER_WIDTH: f32 = 1.0;
pub(crate) const WORKSPACE_GAP: f32 = 2.0 * MAIN_PADDING + WORKSPACE_DIVIDER_WIDTH;
const WIDE_FEED_RATIO: f32 = 0.42;
const WIDE_FEED_MAX_WIDTH: f32 = 720.0;
pub(crate) const TOOLBAR_STACK_WIDTH: f32 = 560.0;
const COMPACT_FEED_MIN_HEIGHT: f32 = 760.0;
const COMPACT_RAIL_MIN_HEIGHT: f32 = 520.0;
const COMPACT_HISTORY_RAIL_MIN_HEIGHT: f32 = 660.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ResponsiveLayout {
    pub(crate) compact_width: bool,
    pub(crate) compact_height: bool,
}

pub(crate) fn responsive_layout(width: f32, height: f32) -> ResponsiveLayout {
    ResponsiveLayout {
        compact_width: width < COMPACT_BREAKPOINT.0,
        compact_height: height < COMPACT_BREAKPOINT.1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ResponsiveGeometry {
    pub(crate) layout: ResponsiveLayout,
    pub(crate) sidebar_width: f32,
    pub(crate) feed_width: f32,
    pub(crate) detail_width: f32,
    pub(crate) feed_min_height: f32,
    pub(crate) rail_min_height: f32,
    pub(crate) history_rail_min_height: f32,
}

#[cfg(test)]
pub(crate) fn responsive_geometry(width: f32, height: f32) -> ResponsiveGeometry {
    geometry_with_panels(width, height, PanelWidths::default())
}

pub(crate) fn geometry_with_panels(
    width: f32,
    height: f32,
    panels: PanelWidths,
) -> ResponsiveGeometry {
    let layout = responsive_layout(width, height);
    let sidebar_width = if layout.compact_width {
        default_sidebar_width(width)
    } else {
        panels
            .sidebar
            .unwrap_or_else(|| default_sidebar_width(width))
            .clamp(SIDEBAR_WIDE_MIN_WIDTH, panels::sidebar_max(width))
    };
    // The sidebar handle occupies part of the existing main padding.
    let inner_width = (width - sidebar_width - 2.0 * MAIN_PADDING).max(0.0);
    let (feed_width, detail_width) = if layout.compact_width {
        (inner_width.max(MIN_FEED_WIDTH), DETAIL_RAIL_MIN_WIDTH)
    } else {
        let default_feed =
            (inner_width * WIDE_FEED_RATIO).clamp(MIN_FEED_WIDTH, WIDE_FEED_MAX_WIDTH);
        let feed = panels.feed.unwrap_or(default_feed).clamp(
            MIN_FEED_WIDTH,
            (inner_width - WORKSPACE_GAP - DETAIL_RAIL_MIN_WIDTH).max(MIN_FEED_WIDTH),
        );
        let detail = (inner_width - feed - WORKSPACE_GAP).max(DETAIL_RAIL_MIN_WIDTH);
        (feed, detail)
    };
    ResponsiveGeometry {
        layout,
        sidebar_width,
        feed_width,
        detail_width,
        feed_min_height: if layout.compact_width {
            COMPACT_FEED_MIN_HEIGHT
        } else {
            0.0
        },
        rail_min_height: if layout.compact_width {
            COMPACT_RAIL_MIN_HEIGHT
        } else {
            0.0
        },
        history_rail_min_height: if layout.compact_width {
            COMPACT_HISTORY_RAIL_MIN_HEIGHT
        } else {
            0.0
        },
    }
}

pub(crate) fn toolbar_stacks(layout: ResponsiveLayout, feed_width: f32) -> bool {
    layout.compact_width || feed_width < TOOLBAR_STACK_WIDTH
}
