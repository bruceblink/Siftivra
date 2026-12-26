//! In-memory VNext Feed use case. Each query owns its complete snapshot.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;
use std::fmt;
use std::sync::Arc;

use super::{ArticleIdentity, CanonicalArticleUrl};

mod catalog;
mod new_items;
mod read;
mod scope;
mod view;
pub use catalog::{FeedCatalog, FeedColumn, FeedSourceClassification, FeedSourceType};
pub use new_items::FeedNewItems;
pub use read::{FeedRead, FeedSourceStatus, FeedSourceUpdate};
pub use scope::FeedScope;
pub use view::{FeedView, FeedViewStatus, VisibleAnchor};

const MAX_SNAPSHOTS: usize = 16;

/// Maximum sources in one Feed refresh, including all of its wire batches.
pub const MAX_FEED_QUERY_SOURCES: usize = 512;

/// A query is bound to the endpoint/node, account and profile supplied by the host.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
pub struct FeedQuery {
    pub scope: FeedScope,
    pub sources: BTreeSet<String>,
    pub since_ms: Option<u64>,
    pub limit: usize,
}

impl fmt::Debug for FeedQuery {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedQuery")
            .field("scope", &self.scope)
            .field("source_count", &self.sources.len())
            .field("since_ms", &self.since_ms)
            .field("limit", &self.limit)
            .finish()
    }
}

/// One source's evidence for an article. Remote IDs are never reading keys.
#[derive(Clone, Eq, PartialEq)]
pub struct ArticleObservation {
    pub source_id: String,
    pub remote_id: String,
    pub original_url: String,
    pub canonical_url: CanonicalArticleUrl,
    pub title: String,
    pub published_at_ms: Option<u64>,
}

impl fmt::Debug for ArticleObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArticleObservation")
            .field("source_id", &self.source_id)
            .field("url", &"<redacted>")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedArticle {
    pub identity: ArticleIdentity,
    pub canonical_url: CanonicalArticleUrl,
    pub observations: Vec<ArticleObservation>,
}

/// Only a complete result may replace a snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedFailure {
    Http(u16),
    Transport,
    InvalidResponse,
    Partial,
    Stale,
    IdentityCollision,
}

/// A bounded, typed explanation for a validated source response.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SourceFailureReason {
    Omitted,
    Unavailable,
    SourceError,
    StaleCache,
    DegradedCache,
    /// The batch was sent but no valid response was received.
    Unverified,
    /// A preceding batch failed before this source was requested.
    NotRequested,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct SourceDiagnostic {
    pub source_id: String,
    pub reason: SourceFailureReason,
    pub omitted: bool,
}

/// Failure details contain source identifiers and typed reasons only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedProblem {
    pub failure: FeedFailure,
    pub sources: Vec<SourceDiagnostic>,
}

impl From<FeedFailure> for FeedProblem {
    fn from(failure: FeedFailure) -> Self {
        Self {
            failure,
            sources: Vec::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct FeedTicket {
    owner: Arc<()>,
    generation: u64,
    query: FeedQuery,
}

impl PartialEq for FeedTicket {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.owner, &other.owner)
            && self.generation == other.generation
            && self.query == other.query
    }
}

impl Eq for FeedTicket {}

impl FeedTicket {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn query(&self) -> &FeedQuery {
        &self.query
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedApply {
    Applied,
    Retained(FeedFailure),
    Rejected,
}

/// The host can restore these positions by identity after a successful refresh.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeedAnchor {
    pub article: ArticleIdentity,
    pub offset_px: u32,
}

#[derive(Debug)]
struct FeedSnapshot {
    articles: Vec<FeedArticle>,
    catalog: Arc<FeedCatalog>,
    source_updates: BTreeMap<String, FeedSourceUpdate>,
    last_viewed_generation: u64,
}

#[derive(Debug, Default)]
pub struct FeedApplication {
    owner: Arc<()>,
    generation: u64,
    pending: Option<FeedTicket>,
    current: Option<FeedQuery>,
    snapshots: BTreeMap<FeedQuery, FeedSnapshot>,
    anchor_origin: Option<Vec<ArticleIdentity>>,
    new_items: new_items::NewItemsTracker,
    pub selection: Option<ArticleIdentity>,
    pub anchor: Option<FeedAnchor>,
    diagnostic: Option<FeedProblem>,
}

impl FeedApplication {
    /// Starts a new request and fences all previous responses in this
    /// application instance. The host must route responses to their owner.
    pub fn start(&mut self, query: FeedQuery) -> Option<FeedTicket> {
        self.start_with_admission(query, Ok::<_, Infallible>)
            .unwrap_or_else(|never| match never {})
    }

    /// Commits the new view only after the host accepts its ticket. The
    /// callback should submit work without blocking. On error it must leave
    /// the ticket unaccepted, and the existing view and pending ticket remain
    /// unchanged. Invalid queries or exhausted generations skip the callback.
    pub fn start_with_admission<R, E>(
        &mut self,
        query: FeedQuery,
        admit: impl FnOnce(FeedTicket) -> Result<R, E>,
    ) -> Result<Option<R>, E> {
        if query.sources.is_empty()
            || query.sources.len() > MAX_FEED_QUERY_SOURCES
            || !(1..=30).contains(&query.limit)
            || query
                .since_ms
                .is_some_and(|ms| !(1..=8_640_000_000_000_000).contains(&ms))
        {
            return Ok(None);
        }
        let Some(generation) = self.generation.checked_add(1) else {
            return Ok(None);
        };
        let ticket = FeedTicket {
            owner: Arc::clone(&self.owner),
            generation,
            query: query.clone(),
        };
        let admitted = admit(ticket.clone())?;
        self.generation = generation;
        let query_changed = self.current.as_ref() != Some(&query);
        if query_changed {
            self.new_items.clear();
        }
        if self
            .current
            .as_ref()
            .is_some_and(|current| current.scope != query.scope)
        {
            self.selection = None;
            self.anchor = None;
            self.anchor_origin = None;
        } else if query_changed {
            self.remember_anchor_origin();
            // A cached query becomes visible immediately, before its refresh
            // completes. Resolve the position against that displayed list now.
            if let Some(snapshot) = self.snapshots.get(&query) {
                self.anchor = view::restore_anchor(
                    self.anchor,
                    self.anchor_origin.as_deref(),
                    &snapshot.articles,
                );
            }
        }
        // A cached result is visible as soon as the query starts, even if its
        // refresh subsequently fails or is cancelled.
        if let Some(snapshot) = self.snapshots.get_mut(&query) {
            snapshot.last_viewed_generation = self.generation;
        }
        if query_changed {
            self.diagnostic = None;
        }
        self.current = Some(query);
        self.pending = Some(ticket);
        Ok(Some(admitted))
    }

    pub fn cancel(&mut self) {
        self.pending = None;
    }

    /// Clear the displayed scope after a new connection is validated. Cached
    /// queries remain isolated by their full scope, and generations never
    /// restart, so an earlier ticket cannot become active again.
    pub fn clear_current(&mut self) {
        self.pending = None;
        self.current = None;
        self.selection = None;
        self.anchor = None;
        self.anchor_origin = None;
        self.diagnostic = None;
        self.new_items.clear();
    }

    /// The latest admitted query, even if it has no successful snapshot yet.
    /// Clearing the current scope removes the query.
    pub fn current_query(&self) -> Option<&FeedQuery> {
        self.current.as_ref()
    }

    pub fn articles(&self) -> &[FeedArticle] {
        self.current
            .as_ref()
            .and_then(|query| self.snapshots.get(query))
            .map_or(&[], |snapshot| snapshot.articles.as_slice())
    }

    /// Catalog belonging to the currently displayed query snapshot.
    pub fn displayed_catalog(&self) -> Option<&FeedCatalog> {
        self.current
            .as_ref()
            .and_then(|query| self.snapshots.get(query))
            .map(|snapshot| snapshot.catalog.as_ref())
    }

    /// Keep the last displayed order when an uncached query is loading.
    /// A position changed while loading instead uses the current displayed list.
    fn remember_anchor_origin(&mut self) {
        if let Some(anchor) = self.anchor {
            let articles = self.articles();
            if articles
                .iter()
                .any(|article| article.identity == anchor.article)
            {
                self.anchor_origin =
                    Some(articles.iter().map(|article| article.identity).collect());
            }
        }
    }

    /// Consumes the active ticket once. Failed results retain only the
    /// snapshot belonging to the exact query.
    pub fn apply(
        &mut self,
        ticket: &FeedTicket,
        result: Result<Vec<ArticleObservation>, FeedProblem>,
    ) -> FeedApply {
        self.apply_with_catalog(ticket, result, Arc::default())
    }

    /// Store the catalog only with a successfully validated snapshot. A failed
    /// or obsolete response cannot replace the displayed catalog.
    pub fn apply_with_catalog(
        &mut self,
        ticket: &FeedTicket,
        result: Result<Vec<ArticleObservation>, FeedProblem>,
        catalog: Arc<FeedCatalog>,
    ) -> FeedApply {
        self.apply_read(
            ticket,
            result.map(|observations| FeedRead {
                observations,
                ..FeedRead::default()
            }),
            catalog,
        )
    }

    /// Store source updates and the catalog only with a complete, current
    /// result. Failed, invalid and obsolete results cannot replace the snapshot.
    pub fn apply_read(
        &mut self,
        ticket: &FeedTicket,
        result: Result<FeedRead, FeedProblem>,
        catalog: Arc<FeedCatalog>,
    ) -> FeedApply {
        if self.pending.as_ref() != Some(ticket) {
            return FeedApply::Rejected;
        }
        self.pending = None;
        let articles = result.and_then(|read| {
            if read
                .observations
                .iter()
                .any(|row| !ticket.query.sources.contains(&row.source_id))
                || read
                    .source_updates
                    .keys()
                    .any(|source| !ticket.query.sources.contains(source))
            {
                return Err(FeedFailure::InvalidResponse.into());
            }
            group_articles(read.observations)
                .map(|articles| (articles, read.source_updates))
                .map_err(FeedProblem::from)
        });
        match articles {
            Ok((articles, source_updates)) => {
                let contains = |id| articles.iter().any(|article| article.identity == id);
                self.selection = self.selection.filter(|id| contains(*id));
                self.remember_anchor_origin();
                self.anchor =
                    view::restore_anchor(self.anchor, self.anchor_origin.as_deref(), &articles);
                self.anchor_origin = None;
                self.diagnostic = None;
                self.new_items.record(&articles, &catalog);
                if !self.snapshots.contains_key(&ticket.query)
                    && self.snapshots.len() >= MAX_SNAPSHOTS
                    && let Some(old) = self
                        .snapshots
                        .iter()
                        .min_by_key(|(_, snapshot)| snapshot.last_viewed_generation)
                        .map(|(query, _)| query.clone())
                {
                    self.snapshots.remove(&old);
                }
                self.snapshots.insert(
                    ticket.query.clone(),
                    FeedSnapshot {
                        articles,
                        catalog,
                        source_updates,
                        last_viewed_generation: self.generation,
                    },
                );
                FeedApply::Applied
            }
            Err(problem) => {
                let failure = problem.failure;
                if failure == FeedFailure::Stale {
                    self.new_items.clear();
                }
                self.diagnostic = Some(problem);
                FeedApply::Retained(failure)
            }
        }
    }
}

fn group_articles(rows: Vec<ArticleObservation>) -> Result<Vec<FeedArticle>, FeedFailure> {
    let mut grouped = BTreeMap::<ArticleIdentity, FeedArticle>::new();
    for row in rows {
        let identity = row.canonical_url.identity();
        let article = grouped.entry(identity).or_insert_with(|| FeedArticle {
            identity,
            canonical_url: row.canonical_url.clone(),
            observations: Vec::new(),
        });
        if article.canonical_url != row.canonical_url {
            return Err(FeedFailure::IdentityCollision);
        }
        article.observations.push(row);
    }
    let mut articles: Vec<_> = grouped.into_values().collect();
    for article in &mut articles {
        article.observations.sort_by(|a, b| {
            b.published_at_ms
                .cmp(&a.published_at_ms)
                .then_with(|| a.source_id.cmp(&b.source_id))
                .then_with(|| a.remote_id.cmp(&b.remote_id))
                .then_with(|| a.title.cmp(&b.title))
                .then_with(|| a.original_url.cmp(&b.original_url))
        });
    }
    articles.sort_by(|a, b| {
        b.observations[0]
            .published_at_ms
            .cmp(&a.observations[0].published_at_ms)
            .then_with(|| a.canonical_url.as_str().cmp(b.canonical_url.as_str()))
    });
    Ok(articles)
}
