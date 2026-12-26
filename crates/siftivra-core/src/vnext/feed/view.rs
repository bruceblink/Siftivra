//! Read-only presentation of the current query's accepted articles.

use super::{
    ArticleIdentity, FeedAnchor, FeedApplication, FeedArticle, FeedFailure, SourceDiagnostic,
};
use std::collections::BTreeSet;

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
    search: String,
}

impl FeedApplication {
    /// Search only the current accepted snapshot. No request is started.
    pub fn view(&self, search: &str) -> FeedView<'_> {
        FeedView {
            app: self,
            search: search.trim().to_lowercase(),
        }
    }

    /// Select a row only if it is visible in the current search.
    pub fn select_visible(&mut self, search: &str, article: ArticleIdentity) -> bool {
        if !self
            .view(search)
            .articles()
            .any(|row| row.identity == article)
        {
            return false;
        }
        self.selection = Some(article);
        true
    }
}

impl FeedView<'_> {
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
        self.search.is_empty()
            || article.observations.iter().any(|observation| {
                observation.title.to_lowercase().contains(&self.search)
                    || observation.source_id.to_lowercase().contains(&self.search)
            })
    }

    /// A selection outside the current search cannot open a detail view.
    pub fn selected(&self) -> Option<&FeedArticle> {
        let selected = self.app.selection?;
        self.articles().find(|article| article.identity == selected)
    }

    /// Resolve an identity to a visible row. If search hides it, use the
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
