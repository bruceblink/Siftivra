use super::{
    DETAIL_RAIL_MIN_WIDTH, MAIN_PADDING, MIN_FEED_WIDTH, SIDEBAR_WIDE_MIN_WIDTH, WORKSPACE_GAP,
};

pub(crate) const SPLITTER_HIT_WIDTH: f32 = MAIN_PADDING;
const SIDEBAR_MAX_WIDTH: f32 = 420.0;

/// Preferred widths survive temporary window constraints and compact layout.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PanelWidths {
    pub(crate) sidebar: Option<f32>,
    pub(crate) feed: Option<f32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SplitPanel {
    Sidebar,
    Feed,
}

pub(super) fn sidebar_max(window_width: f32) -> f32 {
    (window_width - 2.0 * MAIN_PADDING - WORKSPACE_GAP - MIN_FEED_WIDTH - DETAIL_RAIL_MIN_WIDTH)
        .clamp(SIDEBAR_WIDE_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

impl PanelWidths {
    pub(crate) fn preference(self, panel: SplitPanel) -> Option<f32> {
        match panel {
            SplitPanel::Sidebar => self.sidebar,
            SplitPanel::Feed => self.feed,
        }
    }

    pub(crate) fn set(&mut self, panel: SplitPanel, width: Option<f32>) {
        match panel {
            SplitPanel::Sidebar => self.sidebar = width,
            SplitPanel::Feed => self.feed = width,
        }
    }

    pub(crate) fn bounds(panel: SplitPanel, window_width: f32, sidebar_width: f32) -> (f32, f32) {
        match panel {
            SplitPanel::Sidebar => (SIDEBAR_WIDE_MIN_WIDTH, sidebar_max(window_width)),
            SplitPanel::Feed => (
                MIN_FEED_WIDTH,
                (window_width
                    - sidebar_width
                    - 2.0 * MAIN_PADDING
                    - WORKSPACE_GAP
                    - DETAIL_RAIL_MIN_WIDTH)
                    .max(MIN_FEED_WIDTH),
            ),
        }
    }
}
