//! Read-only presentation of the current query's accepted articles.

use super::{
    ArticleIdentity, FeedAnchor, FeedApplication, FeedArticle, FeedCatalog, FeedColumn,
    FeedFailure, FeedSourceType, FeedSourceUpdate, SourceDiagnostic,
};
use std::collections::{BTreeMap, BTreeSet};

/// Distinguishes a successful empty result from a missing or failed snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedViewStatus {
    Idle,
    Loading {
        retained: bool,
    },
    Ready {
        empty: bool,
    },
    Failed {
        failure: FeedFailure,
        retained: bool,
    },
}

/// A position in the filtered list. Offset is measured within the row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VisibleAnchor {
    pub row: usize,
    pub offset_px: u32,
}

/// A borrowed view of one query. Search applies to all observations of a row.
pub struct FeedView<'a> {
    app: &'a FeedApplication,
    catalog: Option<&'a FeedCatalog>,
    filters: FeedFilters,
}

/// The same normalized display criteria are used for rows and new-item notices.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct FeedFilters {
    search: String,
    column: Option<FeedColumn>,
    source_type: Option<FeedSourceType>,
}

impl FeedFilters {
    pub(super) fn new(
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
    ) -> Self {
        Self {
            search: search.trim().to_lowercase(),
            column: column.cloned(),
            source_type,
        }
    }

    pub(super) fn matches(&self, article: &FeedArticle, catalog: Option<&FeedCatalog>) -> bool {
        let search_matches = self.search.is_empty()
            || article.observations.iter().any(|observation| {
                observation.title.to_lowercase().contains(&self.search)
                    || observation.source_id.to_lowercase().contains(&self.search)
            });
        if !search_matches {
            return false;
        }
        if self.column.is_none() && self.source_type.is_none() {
            return true;
        }
        let classification = article
            .observations
            .first()
            .and_then(|representative| catalog?.sources.get(&representative.source_id));
        let column = classification.map_or(&FeedColumn::Unknown, |source| &source.column);
        let source_type =
            classification.map_or(FeedSourceType::Unknown, |source| source.source_type);
        self.column.as_ref().is_none_or(|filter| filter == column)
            && self.source_type.is_none_or(|filter| filter == source_type)
    }
}

impl FeedApplication {
    /// Search only the current accepted snapshot. No request is started.
    pub fn view(&self, search: &str) -> FeedView<'_> {
        self.view_filtered(search, None, None)
    }

    /// Filter the displayed snapshot by its representative source. Search
    /// still matches all observations. Filters do not change the query.
    pub fn view_filtered(
        &self,
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
    ) -> FeedView<'_> {
        FeedView {
            app: self,
            catalog: self.displayed_catalog(),
            filters: FeedFilters::new(search, column, source_type),
        }
    }

    /// Select a row only if it is visible in the current search.
    pub fn select_visible(&mut self, search: &str, article: ArticleIdentity) -> bool {
        self.select_visible_filtered(search, None, None, article)
    }

    /// Select a row only when it matches the current local filters.
    pub fn select_visible_filtered(
        &mut self,
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
        article: ArticleIdentity,
    ) -> bool {
        if !self
            .view_filtered(search, column, source_type)
            .articles()
            .any(|row| row.identity == article)
        {
            return false;
        }
        self.selection = Some(article);
        true
    }

    /// Clear a selection hidden by a changed filter. Returns true only when
    /// an existing selection was cleared.
    pub fn retain_visible_selection(
        &mut self,
        search: &str,
        column: Option<&FeedColumn>,
        source_type: Option<FeedSourceType>,
    ) -> bool {
        if self.selection.is_some()
            && self
                .view_filtered(search, column, source_type)
                .selected()
                .is_none()
        {
            self.selection = None;
            return true;
        }
        false
    }
}

impl FeedView<'_> {
    /// Pending articles for this view's registered display filters.
    pub fn new_items(&self) -> super::FeedNewItems {
        self.app.new_items.for_view(&self.filters)
    }

    /// Updates for the accepted query snapshot, including sources with no
    /// articles. Local display filters do not change this map.
    pub fn source_updates(&self) -> Option<&BTreeMap<String, FeedSourceUpdate>> {
        self.app
            .current
            .as_ref()
            .and_then(|query| self.app.snapshots.get(query))
            .map(|snapshot| &snapshot.source_updates)
    }

    /// Source details for the current query's last failed response.
    pub fn diagnostics(&self) -> &[SourceDiagnostic] {
        self.app
            .diagnostic
            .as_ref()
            .map_or(&[], |problem| &problem.sources)
    }

    /// Status describes the request and its exact query snapshot. An accepted
    /// empty snapshot still counts as retained during a later request.
    pub fn status(&self) -> FeedViewStatus {
        let retained = self
            .app
            .current
            .as_ref()
            .is_some_and(|query| self.app.snapshots.contains_key(query));
        if self.app.pending.is_some() {
            FeedViewStatus::Loading { retained }
        } else if let Some(problem) = &self.app.diagnostic {
            FeedViewStatus::Failed {
                failure: problem.failure,
                retained,
            }
        } else if retained {
            FeedViewStatus::Ready {
                empty: self.app.articles().is_empty(),
            }
        } else {
            FeedViewStatus::Idle
        }
    }

    /// Iterates matching rows without copying the snapshot.
    pub fn articles(&self) -> impl Iterator<Item = &FeedArticle> {
        self.app
            .articles()
            .iter()
            .filter(|article| self.matches(article))
    }

    fn matches(&self, article: &FeedArticle) -> bool {
        self.filters.matches(article, self.catalog)
    }

    /// A selection outside the current search or filters cannot open a detail view.
    pub fn selected(&self) -> Option<&FeedArticle> {
        let selected = self.app.selection?;
        self.articles().find(|article| article.identity == selected)
    }

    /// Resolve an identity to a visible row. If search or filters hide it, use the
    /// closest visible row in the unfiltered order and reset the offset.
    pub fn anchor(&self, anchor: FeedAnchor) -> Option<VisibleAnchor> {
        let articles = self.app.articles();
        let origin = articles
            .iter()
            .position(|article| article.identity == anchor.article)?;
        let mut visible_index = 0;
        let mut nearest = None;
        for (index, article) in articles.iter().enumerate() {
            if self.matches(article) {
                if index == origin {
                    return Some(VisibleAnchor {
                        row: visible_index,
                        offset_px: anchor.offset_px,
                    });
                }
                let distance = index.abs_diff(origin);
                if nearest.is_none_or(|(best, _)| distance < best) {
                    nearest = Some((distance, visible_index));
                }
                visible_index += 1;
            }
        }
        nearest.map(|(_, row)| VisibleAnchor { row, offset_px: 0 })
    }
}

/// Keep the same article when possible. Otherwise choose the nearest surviving
/// article in the previous order, or the closest index in the new list.
pub(super) fn restore_anchor(
    anchor: Option<FeedAnchor>,
    previous: Option<&[ArticleIdentity]>,
    articles: &[FeedArticle],
) -> Option<FeedAnchor> {
    let anchor = anchor?;
    if articles
        .iter()
        .any(|article| article.identity == anchor.article)
    {
        return Some(anchor);
    }
    let previous = previous?;
    let index = previous
        .iter()
        .position(|identity| *identity == anchor.article)?;
    let surviving: BTreeSet<_> = articles.iter().map(|article| article.identity).collect();
    let nearest = previous
        .iter()
        .enumerate()
        .filter(|(_, identity)| surviving.contains(identity))
        .min_by_key(|(position, _)| position.abs_diff(index))
        .map(|(_, identity)| *identity)
        .or_else(|| {
            articles
                .get(index.min(articles.len().saturating_sub(1)))
                .map(|article| article.identity)
        })?;
    Some(FeedAnchor {
        article: nearest,
        offset_px: 0,
    })
}

#[cfg(test)]
mod tests;
