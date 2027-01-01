use crate::window_geometry::{fit_size, initial_size, logical_area};
use crate::{COMPACT_BREAKPOINT, WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};

#[test]
fn desktop_window_minimum_keeps_the_workbench_dimensions_ordered() {
    assert_eq!(WINDOW_MIN_SIZE, (960.0, 640.0));
    assert_eq!(COMPACT_BREAKPOINT, (1200.0, 820.0));
    assert_eq!(WINDOW_INITIAL_SIZE, (1200.0, 742.0));
    assert!(COMPACT_BREAKPOINT.0 > WINDOW_MIN_SIZE.0);
    assert!(COMPACT_BREAKPOINT.1 > WINDOW_MIN_SIZE.1);
    assert!(WINDOW_INITIAL_SIZE.0 >= WINDOW_MIN_SIZE.0);
    assert!(WINDOW_INITIAL_SIZE.1 >= WINDOW_MIN_SIZE.1);
    assert_eq!(WINDOW_INITIAL_SIZE.0, COMPACT_BREAKPOINT.0);
    assert!(WINDOW_INITIAL_SIZE.1 < COMPACT_BREAKPOINT.1);
}

#[test]
fn initial_size_fits_the_work_area_at_the_golden_ratio() {
    assert_eq!(fit_size((1728.0, 1028.0)), WINDOW_INITIAL_SIZE);
    assert_eq!(fit_size((1920.0, 1080.0)), (1261.0, 779.0));
    assert_eq!(fit_size((3840.0, 2160.0)), (1536.0, 949.0));
    assert_eq!(fit_size((1280.0, 820.0)), WINDOW_MIN_SIZE);
    assert_eq!(fit_size((1231.0, 820.0)), WINDOW_MIN_SIZE);
    assert_eq!(fit_size((1280.0, 773.0)), WINDOW_MIN_SIZE);
    assert_eq!(fit_size((1024.0, 768.0)), WINDOW_MIN_SIZE);
    for area in [(1728.0, 1028.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
        let (width, height) = fit_size(area);
        assert!(f64::from(width) <= area.0 && f64::from(height) <= area.1);
        assert!(
            (f64::from(width) / f64::from(height) - std::f64::consts::GOLDEN_RATIO).abs() < 0.002
        );
    }
}

fn display(size: (u32, u32), scale: f64, primary: bool) -> rune::Display {
    rune::Display {
        id: None,
        name: None,
        position: (0, 0),
        size,
        scale,
        primary,
    }
}

#[test]
fn display_scale_and_primary_selection_use_logical_points() {
    assert_eq!(logical_area((3456, 2056), 2.0), Some((1728.0, 1028.0)));
    assert_eq!(logical_area((2560, 1440), 1.25), Some((2048.0, 1152.0)));
    let displays = [
        display((3840, 2160), 1.0, false),
        display((3456, 2056), 2.0, true),
    ];
    assert_eq!(initial_size(&displays), WINDOW_INITIAL_SIZE);
    assert_eq!(
        initial_size(&[display((3840, 2160), 1.0, false)]),
        (1536.0, 949.0)
    );
}

#[test]
fn missing_or_invalid_displays_use_the_fallback() {
    assert_eq!(initial_size(&[]), WINDOW_INITIAL_SIZE);
    for scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(logical_area((3456, 2056), scale), None);
        assert_eq!(
            initial_size(&[display((3456, 2056), scale, true)]),
            WINDOW_INITIAL_SIZE
        );
    }
    assert_eq!(fit_size((0.0, 100.0)), WINDOW_INITIAL_SIZE);
    assert_eq!(fit_size((f64::NAN, 100.0)), WINDOW_INITIAL_SIZE);
    assert_eq!(
        initial_size(&[display((0, 0), 1.0, true)]),
        WINDOW_INITIAL_SIZE
    );
}
