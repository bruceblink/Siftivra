//! Initial window sizing from the display factory, before the native window is shown.

use crate::{WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};
use std::f64::consts::GOLDEN_RATIO;

// Scale the preferred size and the large-display ceiling together.
const INITIAL_SCALE: f64 = 3.0 / 4.0;
const MAX_WIDTH: f64 = 2048.0 * INITIAL_SCALE;
// Leave room for the window frame and some desktop around the initial window.
const WIDTH_FRACTION: f64 = 0.926;
const HEIGHT_FRACTION: f64 = 0.962;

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
    let preferred_width = (width * WIDTH_FRACTION).min(height * HEIGHT_FRACTION * GOLDEN_RATIO);
    let fitted_width = (preferred_width * INITIAL_SCALE).min(MAX_WIDTH);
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
