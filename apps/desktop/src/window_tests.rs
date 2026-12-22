use crate::{COMPACT_BREAKPOINT, WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};

#[test]
fn desktop_window_minimum_keeps_the_workbench_dimensions_ordered() {
    assert_eq!(WINDOW_MIN_SIZE, (960.0, 640.0));
    assert_eq!(COMPACT_BREAKPOINT, (1200.0, 820.0));
    assert_eq!(WINDOW_INITIAL_SIZE, (1920.0, 1080.0));
    assert!(COMPACT_BREAKPOINT.0 > WINDOW_MIN_SIZE.0);
    assert!(COMPACT_BREAKPOINT.1 > WINDOW_MIN_SIZE.1);
    assert!(WINDOW_INITIAL_SIZE.0 >= WINDOW_MIN_SIZE.0);
    assert!(WINDOW_INITIAL_SIZE.1 >= WINDOW_MIN_SIZE.1);
    assert!(WINDOW_INITIAL_SIZE.0 >= COMPACT_BREAKPOINT.0);
    assert!(WINDOW_INITIAL_SIZE.1 >= COMPACT_BREAKPOINT.1);
}
