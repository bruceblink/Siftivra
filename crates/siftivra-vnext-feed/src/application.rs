use std::{
    fmt,
    sync::atomic::{AtomicU64, Ordering},
};

use siftivra_core::vnext::ArticleIdentity;

use crate::domain::{Article, SourceReport};

/// Opaque caller-owned partition keys; these do not attest remote identity or
/// authenticate an account. Endpoint origin and explicit query are separate.
#[derive(Clone, Eq, PartialEq)]
pub struct ScopeIdentity {
    node: String,
    account: String,
    profile: String,
    namespace: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidScopeIdentity;

impl ScopeIdentity {
    pub fn new(
        node: &str,
        account: &str,
        profile: &str,
        namespace: &str,
    ) -> Result<Self, InvalidScopeIdentity> {
        if [node, account, profile, namespace].iter().any(|value| {
            value.is_empty()
                || value.len() > 160
                || value.chars().any(|c| c.is_whitespace() || c.is_control())
        }) {
            return Err(InvalidScopeIdentity);
        }
        Ok(Self {
            node: node.into(),
            account: account.into(),
            profile: profile.into(),
            namespace: namespace.into(),
        })
    }

    pub fn node(&self) -> &str {
        &self.node
    }
    pub fn account(&self) -> &str {
        &self.account
    }
    pub fn profile(&self) -> &str {
        &self.profile
    }
    pub fn namespace(&self) -> &str {
        &self.namespace
    }
}

impl fmt::Debug for ScopeIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ScopeIdentity(<redacted>)")
    }
}

/// Canonical wire representation avoids interpreting an early millisecond value
/// as seconds when the adapter constructs a request again.
#[derive(Clone, Eq, PartialEq)]
pub(crate) enum WireSince {
    Milliseconds(u64),
    Date(String),
}

#[derive(Clone, Eq, PartialEq)]
pub struct FeedScope {
    pub(crate) endpoint: String,
    pub(crate) identity: ScopeIdentity,
    pub(crate) sources: Vec<String>,
    pub(crate) since: Option<WireSince>,
    pub(crate) since_ms: Option<u64>,
    pub(crate) limit: usize,
}

impl FeedScope {
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
    pub fn identity(&self) -> &ScopeIdentity {
        &self.identity
    }
    pub fn source_ids(&self) -> &[String] {
        &self.sources
    }
    pub fn since_ms(&self) -> Option<u64> {
        self.since_ms
    }
    pub fn limit(&self) -> usize {
        self.limit
    }
}

impl fmt::Debug for FeedScope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FeedScope(<redacted>)")
    }
}

static NEXT_REQUEST: AtomicU64 = AtomicU64::new(1);

/// A process-unique ticket across FeedModel instances. Only the model can issue
/// one. No wrap/reuse on exhaustion, no dependence on clocks or remote IDs.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedTicket {
    id: u64,
    scope: FeedScope,
}

impl FeedTicket {
    pub fn id(&self) -> u64 {
        self.id
    }
    pub fn scope(&self) -> &FeedScope {
        &self.scope
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestIdExhausted;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedFailure {
    Http(u16),
    Transport,
    InvalidResponse,
    InvalidIdentity,
    IdentityCollision,
    Capacity,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FeedStatus {
    #[default]
    Idle,
    Loading,
    Ready,
    Cached,
    Empty {
        cached: bool,
    },
    Partial,
    Degraded,
    Unavailable(FeedFailure),
}

/// Diagnostic facts, even without a usable snapshot. Remote free-form error
/// messages are intentionally excluded (they may contain data or credentials).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FeedDiagnostics {
    pub sources: Vec<SourceReport>,
    pub omitted_sources: Vec<String>,
    pub diagnosed_sources: Vec<String>,
    pub error_count: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedSnapshot {
    pub(crate) scope: FeedScope,
    pub generated_at_ms: Option<u64>,
    pub sources: Vec<SourceReport>,
    pub articles: Vec<Article>,
}

impl FeedSnapshot {
    pub fn scope(&self) -> &FeedScope {
        &self.scope
    }
    fn contains(&self, id: ArticleIdentity) -> bool {
        self.articles.iter().any(|article| article.identity == id)
    }
}

pub(crate) enum CompletionKind {
    Replace(Box<FeedSnapshot>, FeedStatus),
    Retain(FeedStatus),
}

/// Only the adapter constructs completions. Application rejects late, replayed,
/// cancelled or other-model completions before changing any visible state.
pub struct FeedCompletion {
    pub(crate) ticket: FeedTicket,
    pub(crate) result: CompletionKind,
    pub(crate) diagnostics: FeedDiagnostics,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyOutcome {
    Replaced,
    Retained,
    IgnoredStale,
}

/// Logical within-row offset; the native UI must separately verify actual
/// scroll projection. Missing anchor identities yield None, not an invented row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ScrollAnchor {
    pub article: ArticleIdentity,
    pub offset: u32,
}

/// A single active view and at most one complete snapshot. No cache of prior
/// scope, queue, IO, persistence or background worker in this slice.
#[derive(Default)]
pub struct FeedModel {
    scope: Option<FeedScope>,
    active: Option<FeedTicket>,
    status: FeedStatus,
    snapshot: Option<(u64, Box<FeedSnapshot>)>,
    diagnostics: FeedDiagnostics,
    selected: Option<ArticleIdentity>,
    anchor: Option<ScrollAnchor>,
}

impl FeedModel {
    pub fn start(&mut self, scope: FeedScope) -> Result<FeedTicket, RequestIdExhausted> {
        let id = NEXT_REQUEST
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| RequestIdExhausted)?;
        let ticket = FeedTicket { id, scope };
        if self.scope.as_ref() != Some(ticket.scope()) {
            self.snapshot = None;
            self.selected = None;
            self.anchor = None;
        }
        self.scope = Some(ticket.scope.clone());
        self.active = Some(ticket.clone());
        self.status = FeedStatus::Loading;
        self.diagnostics = FeedDiagnostics::default();
        Ok(ticket)
    }

    pub fn apply(&mut self, completion: FeedCompletion) -> ApplyOutcome {
        if self.active.as_ref() != Some(&completion.ticket) {
            return ApplyOutcome::IgnoredStale;
        }
        self.active = None;
        self.diagnostics = completion.diagnostics;
        match completion.result {
            CompletionKind::Replace(snapshot, status) => {
                self.status = status;
                self.selected = self.selected.filter(|id| snapshot.contains(*id));
                self.anchor = self
                    .anchor
                    .filter(|anchor| snapshot.contains(anchor.article));
                self.snapshot = Some((completion.ticket.id, snapshot));
                ApplyOutcome::Replaced
            }
            CompletionKind::Retain(status) => {
                self.status = status;
                ApplyOutcome::Retained
            }
        }
    }

    /// Logical cancellation only: no tasks or sockets are owned by this model.
    /// Clear the scope and view to fence an abandoned lifetime.
    pub fn close(&mut self) {
        *self = Self::default();
    }

    /// Position commands are tied to the actual snapshot, not a row index.
    /// An event from a replaced or switched-away view cannot mutate this view.
    pub fn set_position(
        &mut self,
        snapshot_id: u64,
        selected: Option<ArticleIdentity>,
        anchor: Option<ScrollAnchor>,
    ) -> bool {
        let Some((id, snapshot)) = &self.snapshot else {
            return false;
        };
        if *id != snapshot_id
            || selected.is_some_and(|id| !snapshot.contains(id))
            || anchor.is_some_and(|anchor| !snapshot.contains(anchor.article))
        {
            return false;
        }
        self.selected = selected;
        self.anchor = anchor;
        true
    }

    pub fn status(&self) -> FeedStatus {
        self.status
    }
    pub fn scope(&self) -> Option<&FeedScope> {
        self.scope.as_ref()
    }
    pub fn snapshot(&self) -> Option<&FeedSnapshot> {
        self.snapshot
            .as_ref()
            .map(|(_, snapshot)| snapshot.as_ref())
    }
    pub fn snapshot_id(&self) -> Option<u64> {
        self.snapshot.as_ref().map(|(id, _)| *id)
    }
    pub fn diagnostics(&self) -> &FeedDiagnostics {
        &self.diagnostics
    }
    pub fn selected(&self) -> Option<ArticleIdentity> {
        self.selected
    }
    pub fn anchor(&self) -> Option<ScrollAnchor> {
        self.anchor
    }
}
