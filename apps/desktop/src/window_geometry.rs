//! Initial window sizing from the display factory, before the native window is shown.

use crate::{COMPACT_BREAKPOINT, WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};
use std::f64::consts::GOLDEN_RATIO;

const MAX_WIDTH: f64 = 2048.0;
// Leave room for the window frame and some desktop around the initial window.
const WIDTH_FRACTION: f64 = 0.926;
const HEIGHT_FRACTION: f64 = 0.962;
const COMPACT_MARGIN: f64 = 16.0;

pub(crate) fn initial_size(displays: &[rune::Display]) -> (f32, f32) {
    let Some(display) = displays
        .iter()
        .find(|d| d.primary)
        .or_else(|| displays.first())
    else {
        return WINDOW_INITIAL_SIZE;
    };
    // Rune's work-area query is local on macOS and Windows. X11 can require a
    // server round trip, so use the factory's already available bounds there.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    let size = display.work_area().1;
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let size = display.size;
    logical_area(size, display.scale).map_or(WINDOW_INITIAL_SIZE, fit_size)
}

/// Converts physical pixels to logical points. Invalid scale or size uses the
/// fallback rather than interpreting physical pixels as logical points.
pub(crate) fn logical_area(size: (u32, u32), scale: f64) -> Option<(f64, f64)> {
    if size.0 == 0 || size.1 == 0 || !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let area = (f64::from(size.0) / scale, f64::from(size.1) / scale);
    (area.0.is_finite() && area.1.is_finite()).then_some(area)
}

/// Fit a golden-ratio content area within the available logical work area.
/// On very small displays the existing minimum takes priority.
pub(crate) fn fit_size((width, height): (f64, f64)) -> (f32, f32) {
    if !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0 {
        return WINDOW_INITIAL_SIZE;
    }
    let mut preferred = (width * WIDTH_FRACTION)
        .min(height * HEIGHT_FRACTION * GOLDEN_RATIO)
        .min(MAX_WIDTH);
    // Keep the three-column layout when it fits with a small desktop margin.
    let wide = f64::from(COMPACT_BREAKPOINT.0);
    if width >= wide + 2.0 * COMPACT_MARGIN && height >= wide / GOLDEN_RATIO + 2.0 * COMPACT_MARGIN
    {
        preferred = preferred.max(wide);
    }
    let without_margin = width.min(height * GOLDEN_RATIO).min(MAX_WIDTH);
    let fitted_width = if preferred / GOLDEN_RATIO >= f64::from(WINDOW_MIN_SIZE.1) {
        preferred
    } else {
        without_margin
    };
    if fitted_width < f64::from(WINDOW_MIN_SIZE.0)
        || fitted_width / GOLDEN_RATIO < f64::from(WINDOW_MIN_SIZE.1)
    {
        return WINDOW_MIN_SIZE;
    }
    (
        fitted_width.round() as f32,
        (fitted_width / GOLDEN_RATIO).round() as f32,
    )
}
