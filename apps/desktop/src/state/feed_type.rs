use std::collections::BTreeMap;

use siftivra_contract::canonical_batch_source_id;
use siftivra_core::feed::FeedItem;

use crate::feed::SourceCatalog;

use super::State;

/// Filters the loaded Feed using the representative source's reported type.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FeedTypeFilter {
    #[default]
    All,
    Normal,
    Hottest,
    Realtime,
    Unknown,
}

pub(crate) struct FeedTypeIndex(BTreeMap<String, FeedTypeFilter>);

impl FeedTypeIndex {
    /// Disabled sources do not participate in agreement between aliases.
    pub(crate) fn new(catalog: Option<&SourceCatalog>) -> Self {
        let mut types = BTreeMap::new();
        for source in catalog
            .into_iter()
            .flat_map(|catalog| &catalog.sources)
            .filter(|source| !source.disabled)
        {
            let source_type = match source.source_type.as_str() {
                "normal" => FeedTypeFilter::Normal,
                "hottest" => FeedTypeFilter::Hottest,
                "realtime" => FeedTypeFilter::Realtime,
                _ => FeedTypeFilter::Unknown,
            };
            types
                .entry(canonical_batch_source_id(&source.id).to_owned())
                .and_modify(|previous| {
                    if *previous != source_type {
                        *previous = FeedTypeFilter::Unknown;
                    }
                })
                .or_insert(source_type);
        }
        Self(types)
    }

    pub(crate) fn item_type(&self, item: &FeedItem) -> FeedTypeFilter {
        item.representative_source_id
            .as_deref()
            .and_then(|source| self.0.get(canonical_batch_source_id(source)))
            .copied()
            .unwrap_or(FeedTypeFilter::Unknown)
    }
}

impl State {
    /// Change the local view without requesting data or changing the remote source.
    pub(crate) fn select_feed_type(&mut self, filter: FeedTypeFilter) {
        self.feed_type_menu_open = false;
        let changed = self.feed_type_filter != filter;
        if changed {
            self.clear_feed_new_items();
        }
        self.feed_type_filter = filter;
        if changed {
            self.restore_feed_scroll_after_items_change();
        }
        self.retain_visible_feed_selection();
    }
}
