//! Session state for the event timeline and the graph of one selected update.

use siftivra_core::briefing::UpdateKey;
use siftivra_core::evidence::Citation;

/// Display order for every event timeline during this application session.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TimelineOrder {
    #[default]
    OldestFirst,
    NewestFirst,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum GraphSelection {
    Update,
    Source(Citation),
    Relationship(Citation),
}

#[derive(Clone, Default)]
pub(crate) struct GraphState {
    scope: Option<UpdateKey>,
    visible: bool,
    selection: Option<GraphSelection>,
    page: usize,
}

impl GraphState {
    pub(crate) fn visible(&self, key: UpdateKey) -> bool {
        self.scope == Some(key) && self.visible
    }

    pub(crate) fn show(&mut self, key: UpdateKey, visible: bool) {
        if self.scope != Some(key) {
            *self = Self::default();
            self.scope = Some(key);
        }
        self.visible = visible;
    }

    pub(crate) fn select(&mut self, key: UpdateKey, selection: GraphSelection) {
        self.show(key, true);
        self.selection = Some(selection);
    }

    pub(crate) fn selection(&self, key: UpdateKey) -> Option<GraphSelection> {
        (self.scope == Some(key))
            .then(|| self.selection.clone())
            .flatten()
    }

    pub(crate) fn page(&self, key: UpdateKey) -> usize {
        if self.scope == Some(key) {
            self.page
        } else {
            0
        }
    }

    pub(crate) fn set_page(&mut self, key: UpdateKey, page: usize) {
        self.show(key, true);
        self.page = page;
        self.selection = None;
    }
}
