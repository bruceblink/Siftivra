//! Explicit source rights and subscription policy for crawler endpoints.
//!
//! This module is a small in-memory policy boundary. It does not persist a
//! catalog, perform network I/O, store credentials, or infer permission from a
//! public URL. A transport can receive a [`CrawlerEndpoint`] only after the
//! source is approved, the endpoint is active, the review is current, and the
//! user has explicitly opted in to that exact endpoint.

use std::collections::BTreeMap;
use std::fmt;

use crate::{
    CrawlLimits, CrawlerEndpoint, CrawlerRequestPolicy, CrawlerSourceKind, EndpointError,
    RedirectPolicy,
};

/// Rights review state for one source policy.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SourceRightsStatus {
    Candidate,
    Reviewed,
    Approved,
    Blocked,
    Revoked,
}

impl SourceRightsStatus {
    fn can_transition_to(self, next: Self) -> bool {
        if self == next {
            return true;
        }
        matches!(
            (self, next),
            (
                Self::Candidate,
                Self::Reviewed | Self::Blocked | Self::Revoked
            ) | (
                Self::Reviewed,
                Self::Approved | Self::Blocked | Self::Revoked
            ) | (Self::Approved, Self::Blocked | Self::Revoked)
                | (Self::Blocked | Self::Revoked, Self::Reviewed)
        )
    }
}

/// User subscription state for one source endpoint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubscriptionState {
    OptedOut,
    OptedIn,
}

/// A source endpoint policy. Release and commit endpoints use separate
/// `endpoint_id` and parser identities; this type never defines fallback.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceEndpointPolicy {
    source_id: String,
    endpoint_id: String,
    url: String,
    kind: CrawlerSourceKind,
    parser_version: String,
    allowed_hosts: Vec<String>,
    redirect_policy: RedirectPolicy,
    request_policy: CrawlerRequestPolicy,
    parser_limits: CrawlLimits,
    active: bool,
}

impl SourceEndpointPolicy {
    /// Creates an active endpoint with the crawler defaults. The endpoint is
    /// still blocked until its source is approved and explicitly opted in.
    pub fn new(
        source_id: impl Into<String>,
        endpoint_id: impl Into<String>,
        url: impl Into<String>,
        kind: CrawlerSourceKind,
    ) -> Self {
        Self {
            source_id: source_id.into(),
            endpoint_id: endpoint_id.into(),
            url: url.into(),
            kind,
            parser_version: kind.parser_version().to_owned(),
            allowed_hosts: Vec::new(),
            redirect_policy: RedirectPolicy::SameHost,
            request_policy: CrawlerRequestPolicy::default(),
            parser_limits: CrawlLimits::default(),
            active: true,
        }
    }

    pub fn with_parser_version(mut self, parser_version: impl Into<String>) -> Self {
        self.parser_version = parser_version.into();
        self
    }

    pub fn with_allowed_hosts(
        mut self,
        allowed_hosts: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.allowed_hosts = allowed_hosts.into_iter().map(Into::into).collect();
        self
    }

    pub fn with_redirect_policy(mut self, redirect_policy: RedirectPolicy) -> Self {
        self.redirect_policy = redirect_policy;
        self
    }

    pub fn with_request_policy(mut self, request_policy: CrawlerRequestPolicy) -> Self {
        self.request_policy = request_policy;
        self
    }

    pub fn with_parser_limits(mut self, parser_limits: CrawlLimits) -> Self {
        self.parser_limits = parser_limits;
        self
    }

    pub fn inactive(mut self) -> Self {
        self.active = false;
        self
    }

    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    pub fn endpoint_id(&self) -> &str {
        &self.endpoint_id
    }

    pub fn kind(&self) -> CrawlerSourceKind {
        self.kind
    }

    pub fn parser_version(&self) -> &str {
        &self.parser_version
    }

    pub fn active(&self) -> bool {
        self.active
    }

    fn to_endpoint(&self) -> Result<CrawlerEndpoint, RegistryError> {
        if self.parser_version != self.kind.parser_version() {
            return Err(RegistryError::ParserVersionMismatch {
                expected: self.kind.parser_version().to_owned(),
                actual: self.parser_version.clone(),
            });
        }
        let mut endpoint = CrawlerEndpoint::new(
            self.source_id.clone(),
            self.endpoint_id.clone(),
            self.url.clone(),
            self.kind,
        )?;
        if !self.allowed_hosts.is_empty() {
            endpoint = endpoint.with_allowed_hosts(self.allowed_hosts.clone())?;
        }
        endpoint = endpoint.with_redirect_policy(self.redirect_policy);
        endpoint = endpoint.with_request_policy(self.request_policy)?;
        endpoint = endpoint.with_parser_limits(self.parser_limits)?;
        Ok(endpoint)
    }
}

/// A source policy and its independently identified endpoints.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourcePolicy {
    source_id: String,
    label: String,
    status: SourceRightsStatus,
    policy_revision: u64,
    review_expires_at_millis: Option<u64>,
    endpoints: BTreeMap<String, SourceEndpointPolicy>,
}

impl SourcePolicy {
    pub fn new(source_id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            source_id: source_id.into(),
            label: label.into(),
            status: SourceRightsStatus::Candidate,
            policy_revision: 0,
            review_expires_at_millis: None,
            endpoints: BTreeMap::new(),
        }
    }

    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    pub fn status(&self) -> SourceRightsStatus {
        self.status
    }

    pub fn policy_revision(&self) -> u64 {
        self.policy_revision
    }

    pub fn review_expires_at_millis(&self) -> Option<u64> {
        self.review_expires_at_millis
    }

    pub fn endpoint(&self, endpoint_id: &str) -> Option<&SourceEndpointPolicy> {
        self.endpoints.get(endpoint_id)
    }

    pub fn add_endpoint(&mut self, endpoint: SourceEndpointPolicy) -> Result<(), RegistryError> {
        if endpoint.source_id != self.source_id {
            return Err(RegistryError::EndpointSourceMismatch);
        }
        endpoint.to_endpoint()?;
        if self.endpoints.contains_key(&endpoint.endpoint_id) {
            return Err(RegistryError::DuplicateEndpoint {
                source_id: self.source_id.clone(),
                endpoint_id: endpoint.endpoint_id,
            });
        }
        self.endpoints
            .insert(endpoint.endpoint_id.clone(), endpoint);
        Ok(())
    }

    pub fn set_review_expires_at_millis(&mut self, expires_at_millis: Option<u64>) {
        self.review_expires_at_millis = expires_at_millis;
    }

    pub fn transition_status(&mut self, next: SourceRightsStatus) -> Result<(), RegistryError> {
        if !self.status.can_transition_to(next) {
            return Err(RegistryError::InvalidStatusTransition {
                from: self.status,
                to: next,
            });
        }
        if self.status != next {
            self.policy_revision = self
                .policy_revision
                .checked_add(1)
                .ok_or(RegistryError::RevisionOverflow)?;
            self.status = next;
        }
        Ok(())
    }
}

/// In-memory source policy registry. It is intentionally not a persistent
/// catalog and has no credentials or network behavior.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SourceRegistry {
    sources: BTreeMap<String, SourcePolicy>,
    subscriptions: BTreeMap<(String, String), SubscriptionState>,
}

impl SourceRegistry {
    /// Catalog presence only; this never grants permission to fetch a feed.
    pub fn has_registered_sources(&self) -> bool {
        !self.sources.is_empty()
    }

    pub fn register(&mut self, source: SourcePolicy) -> Result<(), RegistryError> {
        if source.source_id.is_empty() {
            return Err(RegistryError::InvalidSourceId);
        }
        if source.endpoints.is_empty() {
            return Err(RegistryError::NoEndpoints {
                source_id: source.source_id,
            });
        }
        if self.sources.contains_key(&source.source_id) {
            return Err(RegistryError::DuplicateSource {
                source_id: source.source_id,
            });
        }
        for endpoint in source.endpoints.values() {
            endpoint.to_endpoint()?;
        }
        self.sources.insert(source.source_id.clone(), source);
        Ok(())
    }

    pub fn source(&self, source_id: &str) -> Option<&SourcePolicy> {
        self.sources.get(source_id)
    }

    pub fn transition_status(
        &mut self,
        source_id: &str,
        next: SourceRightsStatus,
    ) -> Result<(), RegistryError> {
        let source = self
            .sources
            .get_mut(source_id)
            .ok_or_else(|| RegistryError::UnknownSource(source_id.to_owned()))?;
        source.transition_status(next)?;
        if matches!(
            next,
            SourceRightsStatus::Blocked | SourceRightsStatus::Revoked
        ) {
            self.subscriptions
                .retain(|(registered_source_id, _), _| registered_source_id != source_id);
        }
        Ok(())
    }

    /// Resolve a draft without I/O or opt-in. Never guess among eligible feeds.
    /// The actual read must still recheck policy using the selected IDs.
    pub fn preview_target(&self, address: &str, now: u64) -> Option<&SourceEndpointPolicy> {
        let mut feeds = self
            .sources
            .values()
            .filter(|source| ensure_source_usable(source, now).is_ok())
            .flat_map(|source| source.endpoints.values())
            .filter(|ep| {
                ep.active
                    && ep.url == address
                    && matches!(ep.kind, CrawlerSourceKind::Rss | CrawlerSourceKind::Atom)
            });
        let first = feeds.next()?;
        feeds.next().is_none().then_some(first)
    }

    fn active_endpoint(
        &self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<&SourceEndpointPolicy, RegistryError> {
        let source = self
            .source(source_id)
            .ok_or_else(|| RegistryError::UnknownSource(source_id.to_owned()))?;
        ensure_source_usable(source, now_millis)?;
        let endpoint =
            source
                .endpoint(endpoint_id)
                .ok_or_else(|| RegistryError::UnknownEndpoint {
                    source_id: source_id.to_owned(),
                    endpoint_id: endpoint_id.to_owned(),
                })?;
        if !endpoint.active {
            return Err(RegistryError::EndpointInactive {
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        Ok(endpoint)
    }

    /// Call only in response to an explicit preview action. The injected reader
    /// must enforce transport limits and must not follow redirects automatically.
    /// No scheduled endpoint, cursor or validator survives this single read.
    pub fn preview_feed_once(
        &self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        read: impl FnOnce(&str, &CrawlerRequestPolicy) -> crate::CrawlerHttpResponse,
    ) -> Result<crate::CrawlerOutcome, RegistryError> {
        self.try_preview_feed_once(source_id, endpoint_id, now_millis, |url, policy| {
            Ok(read(url, policy))
        })
    }

    /// Fallible variant for bounded transports. Preserve the reader's error
    /// without treating a rejected response as a successful empty feed.
    pub fn try_preview_feed_once<E: From<RegistryError>>(
        &self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        read: impl FnOnce(&str, &CrawlerRequestPolicy) -> Result<crate::CrawlerHttpResponse, E>,
    ) -> Result<crate::CrawlerOutcome, E> {
        let endpoint = self
            .active_endpoint(source_id, endpoint_id, now_millis)?
            .to_endpoint()?;
        if !matches!(
            endpoint.kind,
            CrawlerSourceKind::Rss | CrawlerSourceKind::Atom
        ) {
            return Err(RegistryError::UnsupportedPreviewKind.into());
        }
        let response = read(&endpoint.url, &endpoint.request_policy)?;
        Ok(crate::apply_response(
            &endpoint,
            &response,
            &mut crate::CrawlerState::default(),
            now_millis,
            None,
        ))
    }

    pub fn opt_in(
        &mut self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<(), RegistryError> {
        let endpoint = self.active_endpoint(source_id, endpoint_id, now_millis)?;
        endpoint.to_endpoint()?;
        self.subscriptions.insert(
            (source_id.to_owned(), endpoint_id.to_owned()),
            SubscriptionState::OptedIn,
        );
        Ok(())
    }

    pub fn opt_out(&mut self, source_id: &str, endpoint_id: &str) -> Result<(), RegistryError> {
        let source = self
            .source(source_id)
            .ok_or_else(|| RegistryError::UnknownSource(source_id.to_owned()))?;
        if source.endpoint(endpoint_id).is_none() {
            return Err(RegistryError::UnknownEndpoint {
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        self.subscriptions.insert(
            (source_id.to_owned(), endpoint_id.to_owned()),
            SubscriptionState::OptedOut,
        );
        Ok(())
    }

    pub fn subscription_state(
        &self,
        source_id: &str,
        endpoint_id: &str,
    ) -> Option<SubscriptionState> {
        self.subscriptions
            .get(&(source_id.to_owned(), endpoint_id.to_owned()))
            .copied()
    }

    pub fn endpoint_for_schedule(
        &self,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
    ) -> Result<CrawlerEndpoint, RegistryError> {
        let endpoint = self.active_endpoint(source_id, endpoint_id, now_millis)?;
        if self.subscription_state(source_id, endpoint_id) != Some(SubscriptionState::OptedIn) {
            return Err(RegistryError::NotOptedIn {
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
            });
        }
        endpoint.to_endpoint()
    }
}

fn ensure_source_usable(source: &SourcePolicy, now_millis: u64) -> Result<(), RegistryError> {
    match source.status {
        SourceRightsStatus::Candidate | SourceRightsStatus::Reviewed => {
            return Err(RegistryError::RightsNotApproved {
                source_id: source.source_id.clone(),
                status: source.status,
            });
        }
        SourceRightsStatus::Blocked => {
            return Err(RegistryError::RightsBlocked(source.source_id.clone()));
        }
        SourceRightsStatus::Revoked => {
            return Err(RegistryError::RightsRevoked(source.source_id.clone()));
        }
        SourceRightsStatus::Approved => {}
    }
    if source
        .review_expires_at_millis
        .is_some_and(|expires_at| now_millis >= expires_at)
    {
        return Err(RegistryError::RightsExpired(source.source_id.clone()));
    }
    Ok(())
}

/// Errors raised before a crawler transport may receive an endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegistryError {
    InvalidSourceId,
    DuplicateSource {
        source_id: String,
    },
    NoEndpoints {
        source_id: String,
    },
    UnknownSource(String),
    UnknownEndpoint {
        source_id: String,
        endpoint_id: String,
    },
    DuplicateEndpoint {
        source_id: String,
        endpoint_id: String,
    },
    EndpointSourceMismatch,
    EndpointInactive {
        source_id: String,
        endpoint_id: String,
    },
    NotOptedIn {
        source_id: String,
        endpoint_id: String,
    },
    RightsNotApproved {
        source_id: String,
        status: SourceRightsStatus,
    },
    RightsBlocked(String),
    RightsRevoked(String),
    RightsExpired(String),
    InvalidStatusTransition {
        from: SourceRightsStatus,
        to: SourceRightsStatus,
    },
    ParserVersionMismatch {
        expected: String,
        actual: String,
    },
    UnsupportedPreviewKind,
    RevisionOverflow,
    Endpoint(EndpointError),
}

impl From<EndpointError> for RegistryError {
    fn from(error: EndpointError) -> Self {
        Self::Endpoint(error)
    }
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceId => formatter.write_str("source id is invalid"),
            Self::DuplicateSource { source_id } => write!(formatter, "source {source_id} exists"),
            Self::NoEndpoints { source_id } => {
                write!(formatter, "source {source_id} has no endpoint")
            }
            Self::UnknownSource(source_id) => write!(formatter, "source {source_id} is unknown"),
            Self::UnknownEndpoint {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} is unknown"
            ),
            Self::DuplicateEndpoint {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} exists"
            ),
            Self::EndpointSourceMismatch => {
                formatter.write_str("endpoint source does not match policy source")
            }
            Self::EndpointInactive {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} is inactive"
            ),
            Self::NotOptedIn {
                source_id,
                endpoint_id,
            } => write!(
                formatter,
                "endpoint {endpoint_id} for source {source_id} is not opted in"
            ),
            Self::RightsNotApproved { source_id, status } => {
                write!(formatter, "source {source_id} has rights status {status:?}")
            }
            Self::RightsBlocked(source_id) => write!(formatter, "source {source_id} is blocked"),
            Self::RightsRevoked(source_id) => write!(formatter, "source {source_id} is revoked"),
            Self::RightsExpired(source_id) => {
                write!(formatter, "source {source_id} rights review expired")
            }
            Self::InvalidStatusTransition { from, to } => {
                write!(
                    formatter,
                    "cannot transition rights status {from:?} to {to:?}"
                )
            }
            Self::ParserVersionMismatch { expected, actual } => {
                write!(
                    formatter,
                    "parser version {actual} does not match expected {expected}"
                )
            }
            Self::UnsupportedPreviewKind => {
                formatter.write_str("preview requires an RSS or Atom feed")
            }
            Self::RevisionOverflow => formatter.write_str("source policy revision overflowed"),
            Self::Endpoint(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for RegistryError {}
