use std::collections::HashSet;

use siftivra_core::feed::FeedItem;
use siftivra_core::virtual_feed::{RowKey, ScrollAnchor, VirtualFeedWindow};

use super::{FEED_OVERSCAN_ROWS, FEED_ROW_HEIGHT, State, filtered_items_for_state};

impl State {
    /// Records the scroll anchor emitted by the actual Rune feed viewport.
    #[cfg(test)]
    pub(crate) fn record_feed_scroll(
        &mut self,
        total_rows: usize,
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
    ) {
        self.record_feed_scroll_inner(total_rows, scroll_offset, viewport_height, scope, None);
    }

    /// Records a scroll position with the visible article IDs available.
    ///
    /// A changed filter/source scope keeps the prior article anchor when that
    /// article survives the new result set. If it was removed, the old row
    /// index is clamped to the new set. This makes fallback deterministic and
    /// avoids restoring a numeric offset to an unrelated article.
    pub(crate) fn record_feed_scroll_for_items(
        &mut self,
        items: &[FeedItem],
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
    ) {
        self.record_feed_scroll_inner(
            items.len(),
            scroll_offset,
            viewport_height,
            scope,
            Some(items),
        );
    }

    fn record_feed_scroll_inner(
        &mut self,
        total_rows: usize,
        scroll_offset: f64,
        viewport_height: f64,
        scope: &str,
        items: Option<&[FeedItem]>,
    ) {
        let scope_changed = !self.feed_scroll_scope.is_empty() && self.feed_scroll_scope != scope;
        let previous_anchor = self.feed_scroll_anchor;
        let previous_anchor_id = self.feed_scroll_anchor_id.clone();
        if self.feed_scroll_scope != scope {
            self.feed_scroll_scope = scope.to_owned();
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
        }
        let viewport_height = if viewport_height.is_finite() && viewport_height > 0.0 {
            viewport_height
        } else {
            FEED_ROW_HEIGHT
        };
        self.feed_scroll_viewport_height = viewport_height;
        let scroll_offset = if scope_changed {
            match (previous_anchor, items) {
                (Some(anchor), Some(items)) => VirtualFeedWindow::new(
                    total_rows,
                    FEED_ROW_HEIGHT,
                    viewport_height,
                    0.0,
                    FEED_OVERSCAN_ROWS,
                )
                .map(|window| {
                    let index = previous_anchor_id
                        .as_deref()
                        .and_then(|id| items.iter().position(|item| item.id == id))
                        .unwrap_or_else(|| anchor.row.index().min(total_rows.saturating_sub(1)));
                    window.restore_anchor(ScrollAnchor::new(
                        RowKey::new(index),
                        anchor.intra_row_offset,
                    ))
                })
                .unwrap_or(0.0),
                _ => 0.0,
            }
        } else {
            scroll_offset
        };
        let Some(window) = VirtualFeedWindow::new(
            total_rows,
            FEED_ROW_HEIGHT,
            viewport_height,
            scroll_offset,
            FEED_OVERSCAN_ROWS,
        ) else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
            return;
        };
        self.feed_scroll_offset = window.normalized_scroll_offset();
        self.feed_scroll_anchor = window.anchor();
        self.feed_scroll_anchor_id = self
            .feed_scroll_anchor
            .and_then(|anchor| items.and_then(|rows| rows.get(anchor.row.index())))
            .map(|item| item.id.clone());
    }

    /// Rebinds the stored anchor after a feed snapshot changes without
    /// changing the current filter scope. The article ID wins when present;
    /// an old row index is the deterministic fallback after deletion.
    pub(crate) fn restore_feed_scroll_after_items_change(&mut self) {
        self.feed_scroll_restore = None;
        let Some(anchor) = self.feed_scroll_anchor else {
            return;
        };
        let viewport_height = if self.feed_scroll_viewport_height.is_finite()
            && self.feed_scroll_viewport_height > 0.0
        {
            self.feed_scroll_viewport_height
        } else {
            FEED_ROW_HEIGHT
        };
        // The viewport indexes the filtered rows, including source, column,
        // type and reading-state filters. Use the same rows when rebinding.
        let visible_items = filtered_items_for_state(self);
        let Some(window) = VirtualFeedWindow::new(
            visible_items.len(),
            FEED_ROW_HEIGHT,
            viewport_height,
            0.0,
            FEED_OVERSCAN_ROWS,
        ) else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
            return;
        };
        let index = self
            .feed_scroll_anchor_id
            .as_deref()
            .and_then(|id| visible_items.iter().position(|item| item.id == id))
            .or_else(|| {
                self.feed_scroll_anchor_id
                    .as_deref()
                    .and_then(|id| self.nearest_visible_feed_index(id, &visible_items))
            })
            .unwrap_or_else(|| {
                anchor
                    .row
                    .index()
                    .min(visible_items.len().saturating_sub(1))
            });
        let offset = window.restore_anchor(ScrollAnchor::new(
            RowKey::new(index),
            anchor.intra_row_offset,
        ));
        let remapped = VirtualFeedWindow::new(
            visible_items.len(),
            FEED_ROW_HEIGHT,
            viewport_height,
            offset,
            FEED_OVERSCAN_ROWS,
        )
        .and_then(|window| {
            let anchor = window.anchor()?;
            let article_id = visible_items
                .get(anchor.row.index())
                .map(|item| item.id.clone());
            Some((window.normalized_scroll_offset(), anchor, article_id))
        });
        if let Some((offset, anchor, article_id)) = remapped {
            self.feed_scroll_offset = offset;
            self.feed_scroll_restore = Some(offset);
            self.feed_scroll_anchor = Some(anchor);
            self.feed_scroll_anchor_id = article_id;
        } else {
            self.feed_scroll_anchor = None;
            self.feed_scroll_anchor_id = None;
            self.feed_scroll_offset = 0.0;
        }
    }

    /// Find the closest surviving row in the original feed order when a
    /// filter hides the anchor. Prefer the following row on a tie.
    fn nearest_visible_feed_index(&self, id: &str, visible: &[&FeedItem]) -> Option<usize> {
        let old_index = self.feed_items.iter().position(|item| item.id == id)?;
        let ids: HashSet<&str> = visible.iter().map(|item| item.id.as_str()).collect();
        let (_, nearest) = self
            .feed_items
            .iter()
            .enumerate()
            .filter(|(_, item)| ids.contains(item.id.as_str()))
            .min_by_key(|(index, _)| (index.abs_diff(old_index), *index < old_index))?;
        visible.iter().position(|item| item.id == nearest.id)
    }
}
