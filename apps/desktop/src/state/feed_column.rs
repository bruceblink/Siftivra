use std::collections::BTreeMap;

use siftivra_contract::canonical_batch_source_id;
use siftivra_core::feed::FeedItem;

use crate::feed::SourceCatalog;

use super::State;

/// A local filter over the currently displayed Feed snapshot.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum FeedColumnFilter {
    #[default]
    All,
    Column(String),
    Uncategorized,
    Unknown,
}

/// Indexes one displayed directory for repeated row filtering. Column membership
/// comes from each source's `column`, as in the upstream Feed. Disabled sources
/// cannot be selected for collection and do not affect alias agreement.
pub(crate) struct FeedColumnIndex(BTreeMap<String, FeedColumnFilter>);

impl FeedColumnIndex {
    pub(crate) fn new(catalog: Option<&SourceCatalog>) -> Self {
        let mut columns = BTreeMap::new();
        for source in catalog
            .into_iter()
            .flat_map(|catalog| &catalog.sources)
            .filter(|source| !source.disabled)
        {
            let column = match source.column.as_deref() {
                Some(id) if !id.trim().is_empty() => FeedColumnFilter::Column(id.to_owned()),
                Some(_) => FeedColumnFilter::Unknown,
                None => FeedColumnFilter::Uncategorized,
            };
            columns
                .entry(canonical_batch_source_id(&source.id).to_owned())
                .and_modify(|previous| {
                    if *previous != column {
                        *previous = FeedColumnFilter::Unknown;
                    }
                })
                .or_insert(column);
        }
        Self(columns)
    }

    /// Conflicting aliases and missing source metadata remain unknown.
    pub(crate) fn item_column(&self, item: &FeedItem) -> FeedColumnFilter {
        item.representative_source_id
            .as_deref()
            .and_then(|source| self.0.get(canonical_batch_source_id(source)))
            .cloned()
            .unwrap_or(FeedColumnFilter::Unknown)
    }
}

impl State {
    /// Changes only the local view. Remote refresh scope and time remain intact.
    pub(crate) fn select_feed_column(&mut self, filter: FeedColumnFilter) {
        self.feed_column_menu_open = false;
        let filter = match filter {
            FeedColumnFilter::Column(id) if id.trim().is_empty() => FeedColumnFilter::Unknown,
            filter => filter,
        };
        let changed = self.feed_column_filter != filter;
        if changed {
            self.clear_feed_new_items();
        }
        self.feed_column_filter = filter;
        if changed {
            self.restore_feed_scroll_after_items_change();
        }
        self.retain_visible_feed_selection();
    }

    /// Lists the columns in the displayed catalog, keeping their reported names.
    pub(crate) fn feed_column_options(&self) -> Vec<(FeedColumnFilter, String)> {
        let mut columns = BTreeMap::new();
        if let Some(catalog) = &self.displayed_source_catalog {
            for column in &catalog.columns {
                if !column.id.trim().is_empty() {
                    columns.insert(column.id.clone(), column.name.clone());
                }
            }
            for source in &catalog.sources {
                if let Some(id) = &source.column
                    && !id.trim().is_empty()
                {
                    columns.entry(id.clone()).or_insert_with(|| {
                        source
                            .column_name
                            .as_ref()
                            .filter(|name| !name.trim().is_empty())
                            .unwrap_or(id)
                            .clone()
                    });
                }
            }
        }
        if let FeedColumnFilter::Column(id) = &self.feed_column_filter
            && !id.trim().is_empty()
        {
            columns.entry(id.clone()).or_insert_with(|| id.clone());
        }
        let mut options = vec![(FeedColumnFilter::All, "All columns".into())];
        options.extend(columns.into_iter().map(|(id, name)| {
            let label = if name.trim().is_empty() {
                id.clone()
            } else {
                name
            };
            (FeedColumnFilter::Column(id), label)
        }));
        options.push((FeedColumnFilter::Uncategorized, "Uncategorized".into()));
        options.push((FeedColumnFilter::Unknown, "Unknown column".into()));
        options
    }
}
