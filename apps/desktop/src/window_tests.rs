use crate::{WINDOW_INITIAL_SIZE, WINDOW_MIN_SIZE};

#[test]
fn desktop_window_minimum_keeps_the_workbench_dimensions_ordered() {
    assert!(WINDOW_MIN_SIZE.0 >= 1_200.0);
    assert!(WINDOW_MIN_SIZE.1 >= 820.0);
    assert!(WINDOW_INITIAL_SIZE.0 >= WINDOW_MIN_SIZE.0);
    assert!(WINDOW_INITIAL_SIZE.1 >= WINDOW_MIN_SIZE.1);
}
