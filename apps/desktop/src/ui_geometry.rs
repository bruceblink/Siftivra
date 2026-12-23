use crate::COMPACT_BREAKPOINT;

const DETAIL_RAIL_MIN_WIDTH: f32 = 520.0;
pub(crate) const MIN_FEED_WIDTH: f32 = 320.0;
pub(crate) const MAIN_PADDING: f32 = 16.0;
const SIDEBAR_MIN_WIDTH: f32 = 149.0;
const SIDEBAR_RATIO: f32 = 0.208;
pub(crate) const WORKSPACE_GAP: f32 = 12.0;
pub(crate) const WORKSPACE_DIVIDER_WIDTH: f32 = 1.0;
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

pub(crate) fn responsive_geometry(width: f32, height: f32) -> ResponsiveGeometry {
    let layout = responsive_layout(width, height);
    let sidebar_width = (width * SIDEBAR_RATIO).clamp(SIDEBAR_MIN_WIDTH, 420.0);
    let inner_width = (width - sidebar_width - 2.0 * MAIN_PADDING).max(0.0);
    let (feed_width, detail_width) = if layout.compact_width {
        (inner_width.max(MIN_FEED_WIDTH), DETAIL_RAIL_MIN_WIDTH)
    } else {
        let feed = (inner_width * WIDE_FEED_RATIO)
            .clamp(MIN_FEED_WIDTH, WIDE_FEED_MAX_WIDTH)
            .min((inner_width - DETAIL_RAIL_MIN_WIDTH).max(MIN_FEED_WIDTH));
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
