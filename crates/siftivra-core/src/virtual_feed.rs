//! Bounded geometry for virtual Feed rows and scroll anchors.
//!
//! This module contains no UI or I/O code. It turns a finite row count and a
//! fixed row height into the contiguous row range that a host should render.
//! Scroll offsets are normalized at this boundary so a host cannot request a
//! negative, non-finite, or out-of-content position.

use std::ops::Range;

/// A stable row identity derived from a Feed snapshot index.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RowKey(usize);

impl RowKey {
    /// Creates a row key from an index. The caller can validate it against a
    /// [`VirtualFeedWindow`] with [`VirtualFeedWindow::row_key`].
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

/// A stable position within a row at a specific scroll offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollAnchor {
    pub row: RowKey,
    pub intra_row_offset: f64,
}

impl ScrollAnchor {
    pub const fn new(row: RowKey, intra_row_offset: f64) -> Self {
        Self {
            row,
            intra_row_offset,
        }
    }
}

/// Sanitized geometry for a fixed-height virtual Feed list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualFeedWindow {
    total_rows: usize,
    row_height: f64,
    viewport_height: f64,
    scroll_offset: f64,
    overscan_rows: usize,
}

impl VirtualFeedWindow {
    /// Builds a window when row and viewport dimensions are finite and > 0.
    /// Invalid dimensions return `None`; an invalid scroll offset is reset to
    /// the top of the list and a valid offset is clamped to its content.
    pub fn new(
        total_rows: usize,
        row_height: f64,
        viewport_height: f64,
        scroll_offset: f64,
        overscan_rows: usize,
    ) -> Option<Self> {
        if !row_height.is_finite()
            || row_height <= 0.0
            || !viewport_height.is_finite()
            || viewport_height <= 0.0
        {
            return None;
        }

        let scroll_offset = if scroll_offset.is_finite() && scroll_offset >= 0.0 {
            scroll_offset
        } else {
            0.0
        };
        let window = Self {
            total_rows,
            row_height,
            viewport_height,
            scroll_offset,
            overscan_rows,
        };
        Some(window)
    }

    pub const fn total_rows(self) -> usize {
        self.total_rows
    }

    pub const fn row_height(self) -> f64 {
        self.row_height
    }

    pub const fn viewport_height(self) -> f64 {
        self.viewport_height
    }

    pub const fn overscan_rows(self) -> usize {
        self.overscan_rows
    }

    /// The finite scroll position after content-bound clamping.
    pub fn normalized_scroll_offset(self) -> f64 {
        self.scroll_offset.min(self.max_scroll_offset())
    }

    /// Total content height. A product that exceeds `f64` is capped at its
    /// largest finite value so later calculations remain finite.
    pub fn content_height(self) -> f64 {
        finite_product(self.total_rows as f64, self.row_height)
    }

    /// The half-open row range that intersects the viewport plus overscan.
    pub fn visible_range(self) -> Range<usize> {
        if self.total_rows == 0 {
            return 0..0;
        }

        let scroll_offset = self.normalized_scroll_offset();
        let first_visible = row_index_at(scroll_offset, self.row_height, self.total_rows);
        let viewport_end = finite_sum(scroll_offset, self.viewport_height)
            .min(self.content_height())
            .max(scroll_offset);
        let visible_end = row_index_end(viewport_end, self.row_height, self.total_rows);
        let start = first_visible.saturating_sub(self.overscan_rows);
        let end = visible_end
            .saturating_add(self.overscan_rows)
            .min(self.total_rows);
        start..end.max(start.saturating_add(1).min(self.total_rows))
    }

    /// Returns a row key only when the index belongs to this list.
    pub fn row_key(self, index: usize) -> Option<RowKey> {
        (index < self.total_rows).then_some(RowKey::new(index))
    }

    /// Converts the normalized scroll position into a stable row anchor.
    pub fn anchor(self) -> Option<ScrollAnchor> {
        if self.total_rows == 0 {
            return None;
        }

        let scroll_offset = self.normalized_scroll_offset();
        let row_index = row_index_at(scroll_offset, self.row_height, self.total_rows);
        let row_start = finite_product(row_index as f64, self.row_height);
        let intra_row_offset = (scroll_offset - row_start).max(0.0).min(self.row_height);
        Some(ScrollAnchor::new(RowKey::new(row_index), intra_row_offset))
    }

    /// Restores an anchor into this list and clamps it to the valid scroll
    /// extent. Unknown row keys and non-finite intra-row offsets fail closed.
    pub fn restore_anchor(self, anchor: ScrollAnchor) -> f64 {
        if self.total_rows == 0 {
            return 0.0;
        }

        let row_index = anchor.row.index().min(self.total_rows - 1);
        let intra_row_offset =
            if anchor.intra_row_offset.is_finite() && anchor.intra_row_offset >= 0.0 {
                anchor.intra_row_offset.min(self.row_height)
            } else {
                0.0
            };
        finite_sum(
            finite_product(row_index as f64, self.row_height),
            intra_row_offset,
        )
        .min(self.max_scroll_offset())
    }

    fn max_scroll_offset(self) -> f64 {
        (self.content_height() - self.viewport_height).max(0.0)
    }
}

fn finite_product(left: f64, right: f64) -> f64 {
    let product = left * right;
    if product.is_finite() {
        product
    } else {
        f64::MAX
    }
}

fn finite_sum(left: f64, right: f64) -> f64 {
    let sum = left + right;
    if sum.is_finite() { sum } else { f64::MAX }
}

fn row_index_at(offset: f64, row_height: f64, total_rows: usize) -> usize {
    let quotient = (offset / row_height).floor();
    if quotient.is_finite() && quotient >= 0.0 {
        (quotient as usize).min(total_rows - 1)
    } else {
        total_rows - 1
    }
}

fn row_index_end(offset: f64, row_height: f64, total_rows: usize) -> usize {
    let quotient = (offset / row_height).ceil();
    if quotient.is_finite() && quotient >= 0.0 {
        (quotient as usize).min(total_rows)
    } else {
        total_rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visible_range_includes_overscan_and_clamps_to_rows() {
        let window = VirtualFeedWindow::new(100, 20.0, 100.0, 45.0, 1).unwrap();

        assert_eq!(window.visible_range(), 1..9);
        assert_eq!(window.normalized_scroll_offset(), 45.0);
    }

    #[test]
    fn empty_window_has_no_rows_or_anchor() {
        let window = VirtualFeedWindow::new(0, 20.0, 100.0, 40.0, 2).unwrap();

        assert_eq!(window.visible_range(), 0..0);
        assert!(window.anchor().is_none());
        assert_eq!(
            window.restore_anchor(ScrollAnchor::new(RowKey::new(9), 5.0)),
            0.0
        );
    }

    #[test]
    fn invalid_dimensions_are_rejected_and_bad_offsets_reset() {
        assert!(VirtualFeedWindow::new(1, 0.0, 10.0, 0.0, 0).is_none());
        assert!(VirtualFeedWindow::new(1, f64::NAN, 10.0, 0.0, 0).is_none());
        assert!(VirtualFeedWindow::new(1, 10.0, f64::INFINITY, 0.0, 0).is_none());

        let negative = VirtualFeedWindow::new(10, 10.0, 20.0, -5.0, 0).unwrap();
        let infinite = VirtualFeedWindow::new(10, 10.0, 20.0, f64::INFINITY, 0).unwrap();
        assert_eq!(negative.normalized_scroll_offset(), 0.0);
        assert_eq!(infinite.normalized_scroll_offset(), 0.0);
    }

    #[test]
    fn offsets_beyond_content_are_clamped() {
        let window = VirtualFeedWindow::new(10, 20.0, 50.0, 999.0, 0).unwrap();

        assert_eq!(window.content_height(), 200.0);
        assert_eq!(window.normalized_scroll_offset(), 150.0);
        assert_eq!(window.visible_range(), 7..10);
    }

    #[test]
    fn row_keys_are_bounded_and_anchors_round_trip() {
        let window = VirtualFeedWindow::new(100, 20.0, 100.0, 47.0, 0).unwrap();
        let anchor = window.anchor().unwrap();

        assert_eq!(anchor.row, RowKey::new(2));
        assert_eq!(anchor.intra_row_offset, 7.0);
        assert_eq!(window.restore_anchor(anchor), 47.0);
        assert_eq!(window.row_key(99), Some(RowKey::new(99)));
        assert_eq!(window.row_key(100), None);
    }

    #[test]
    fn restore_anchor_clamps_unknown_rows_and_invalid_offsets() {
        let window = VirtualFeedWindow::new(10, 20.0, 50.0, 0.0, 0).unwrap();

        assert_eq!(
            window.restore_anchor(ScrollAnchor::new(RowKey::new(999), 999.0)),
            150.0
        );
        assert_eq!(
            window.restore_anchor(ScrollAnchor::new(RowKey::new(4), f64::NAN)),
            80.0
        );
    }

    #[test]
    fn huge_geometry_remains_finite_and_bounded() {
        let window = VirtualFeedWindow::new(usize::MAX, f64::MAX, 1.0, f64::MAX, 2).unwrap();

        assert!(window.content_height().is_finite());
        let range = window.visible_range();
        assert!(range.start < range.end);
        assert!(window.normalized_scroll_offset().is_finite());
        assert!(window.restore_anchor(window.anchor().unwrap()).is_finite());
    }
}
