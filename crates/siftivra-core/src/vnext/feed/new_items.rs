//! Session-only notices for newly visible articles in one admitted query.

use std::collections::BTreeSet;
use std::fmt;

use super::view::FeedFilters;
use super::{
    ArticleIdentity, FeedAnchor, FeedApplication, FeedArticle, FeedCatalog, FeedColumn,
    FeedSourceType,
};

const MAX_SEEN_ARTICLES: usize = 10_000;

/// A lower bound when tracking has reached its limit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FeedNewItems {
    pub count: usize,
    pub tracking_limited: bool,
}

#[derive(Default)]
pub(super) struct NewItemsTracker {
    filters: FeedFilters,
    seen: BTreeSet<ArticleIdentity>,
    pending: BTreeSet<ArticleIdentity>,
    had_items: bool,
    limited: bool,
}

impl fmt::Debug for NewItemsTracker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("NewItemsTracker")
            .field("seen_count", &self.seen.len())
            .field("pending_count", &self.pending.len())
            .field("had_items", &self.had_items)
            .field("limited", &self.limited)
            .finish_non_exhaustive()
    }
}

impl NewItemsTracker {
    /// Drop the previous baseline while keeping the registered display filters.
    pub(super) fn clear(&mut self) {
        self.seen.clear();
        self.pending.clear();
        self.had_items = false;
        self.limited = false;
    }

    /// Only complete accepted snapshots reach this method. Track all identities
    /// to avoid recounting rows that disappear or change their representation.
    pub(super) fn record(&mut self, articles: &[FeedArticle], catalog: &FeedCatalog) {
        let visible: BTreeSet<_> = articles
            .iter()
            .filter(|article| self.filters.matches(article, Some(catalog)))
            .map(|article| article.identity)
            .collect();
        self.pending.retain(|identity| visible.contains(identity));
        if !self.limited {
            let mut overflow = false;
            for article in articles {
                let identity = article.identity;
                if self.seen.contains(&identity) {
                    continue;
                }
                if self.had_items && visible.contains(&identity) {
                    if self.pending.len() < MAX_SEEN_ARTICLES {
                        self.pending.insert(identity);
                    } else {
                        overflow = true;
                    }
                }
                if self.seen.len() < MAX_SEEN_ARTICLES {
                    self.seen.insert(identity);
                } else {
                    overflow = true;
                }
            }
            if overflow {
                self.limited = true;
                self.seen.clear();
            }
        }
        self.had_items = !articles.is_empty();
    }

    pub(super) fn for_view(&self, filters: &FeedFilters) -> FeedNewItems {
        if filters != &self.filters {
            return FeedNewItems::default();
        }
        FeedNewItems {
            count: self.pending.len(),
            tracking_limited: self.limited,
        }
    }
}

impl FeedApplication {
    /// Register the current display filters. Changing them starts a new
    /// baseline on the next successful refresh.
    pub fn set_notice_filters(
        &mut self,
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
    ) -> bool {
        let filters = FeedFilters::new(search, column, source_type);
        if filters == self.new_items.filters {
            return false;
        }
        self.new_items.clear();
        self.new_items.filters = filters;
        true
    }

    /// Acknowledge the visible notice and return the top row for the host to
    /// scroll to. The current article selection remains unchanged.
    pub fn acknowledge_new_items(&mut self) -> Option<FeedAnchor> {
        if self.new_items.pending.is_empty() {
            return None;
        }
        let catalog = self.displayed_catalog();
        let article = self
            .articles()
            .iter()
            .find(|article| self.new_items.filters.matches(article, catalog))?
            .identity;
        let anchor = FeedAnchor {
            article,
            offset_px: 0,
        };
        self.anchor = Some(anchor);
        self.new_items.pending.clear();
        Some(anchor)
    }
}
