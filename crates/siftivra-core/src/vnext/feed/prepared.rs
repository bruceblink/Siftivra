//! Cancellable preparation of a complete Feed response before host projection.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use super::{
    ArticleIdentity, ArticleObservation, FeedArticle, FeedFailure, FeedProblem, FeedQuery,
    FeedRead, FeedSourceUpdate, FeedTicket,
};

const CHECK_INTERVAL: usize = 64;

/// A validated, grouped response bound to the ticket that produced it.
/// Its fields remain private so callers cannot change the validated result.
#[derive(Debug)]
pub struct PreparedFeedRead {
    pub(super) ticket: FeedTicket,
    pub(super) articles: Vec<FeedArticle>,
    pub(super) source_updates: BTreeMap<String, FeedSourceUpdate>,
}

impl PreparedFeedRead {
    /// Prepare on the reading task. Cancellation returns no result, and no
    /// partial rows can be published. The host still checks the ticket on apply.
    pub fn prepare(
        ticket: &FeedTicket,
        read: FeedRead,
        mut active: impl FnMut() -> bool,
    ) -> Option<Result<Self, FeedProblem>> {
        if !active() {
            return None;
        }
        for (index, source) in read.source_updates.keys().enumerate() {
            if index % CHECK_INTERVAL == 0 && !active() {
                return None;
            }
            if !ticket.query.sources.contains(source) {
                return Some(Err(FeedFailure::InvalidResponse.into()));
            }
        }
        let articles = group_articles(read.observations, &ticket.query, &mut active)?;
        Some(articles.map(|articles| Self {
            ticket: ticket.clone(),
            articles,
            source_updates: read.source_updates,
        }))
    }
}

fn group_articles(
    rows: Vec<ArticleObservation>,
    query: &FeedQuery,
    active: &mut impl FnMut() -> bool,
) -> Option<Result<Vec<FeedArticle>, FeedProblem>> {
    let mut grouped = BTreeMap::<ArticleIdentity, FeedArticle>::new();
    for (index, row) in rows.into_iter().enumerate() {
        if index % CHECK_INTERVAL == 0 && !active() {
            return None;
        }
        if !query.sources.contains(&row.source_id) {
            return Some(Err(FeedFailure::InvalidResponse.into()));
        }
        let identity = row.canonical_url.identity();
        let article = grouped.entry(identity).or_insert_with(|| FeedArticle {
            identity,
            canonical_url: row.canonical_url.clone(),
            observations: Vec::new(),
        });
        if article.canonical_url != row.canonical_url {
            return Some(Err(FeedFailure::IdentityCollision.into()));
        }
        article.observations.push(row);
    }
    let mut articles: Vec<_> = grouped.into_values().collect();
    for (index, article) in articles.iter_mut().enumerate() {
        let large_group = article.observations.len() > CHECK_INTERVAL;
        if (index % CHECK_INTERVAL == 0 || large_group) && !active() {
            return None;
        }
        article.observations.sort_by(observation_order);
        if large_group && !active() {
            return None;
        }
    }
    if !active() {
        return None;
    }
    articles.sort_by(|a, b| {
        b.observations[0]
            .published_at_ms
            .cmp(&a.observations[0].published_at_ms)
            .then_with(|| a.canonical_url.as_str().cmp(b.canonical_url.as_str()))
    });
    active().then_some(Ok(articles))
}

fn observation_order(a: &ArticleObservation, b: &ArticleObservation) -> Ordering {
    b.published_at_ms
        .cmp(&a.published_at_ms)
        .then_with(|| a.source_id.cmp(&b.source_id))
        .then_with(|| a.remote_id.cmp(&b.remote_id))
        .then_with(|| a.title.cmp(&b.title))
        .then_with(|| a.original_url.cmp(&b.original_url))
        .then_with(|| a.remote_id_kind.cmp(&b.remote_id_kind))
        .then_with(|| a.observed_at_ms.cmp(&b.observed_at_ms))
}

#[cfg(test)]
mod tests;
