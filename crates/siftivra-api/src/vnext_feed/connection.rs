//! Explicit, redirect-free LatestNews connection for the VNext Feed.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use siftivra_contract::canonical_batch_source_id;
use siftivra_core::vnext::feed::{
    ArticleObservation, FeedCatalog, FeedFailure, FeedProblem, FeedQuery, FeedRead, FeedScope,
    FeedTicket, MAX_FEED_QUERY_SOURCES,
};
use url::Url;

use super::{decode_feed_for_request, diagnostics, feed_query, query_batch_request};
use crate::protocol::HttpRequest;
use crate::source_request::MAX_SOURCE_SELECTOR_COUNT;
use crate::{
    NetworkErrorKind, NodeDiscoveryError, RedirectFreeTransport, RemoteNodeIdentity, RequestId,
    ResponseError, SOURCES_PATH, TransportError, build_source_batch_request, decode_sources,
    discover_node,
};

const MAX_CATALOG_SOURCES: usize = 512;

mod catalog;

/// Errors expose only the stage that failed. Transport details can contain URLs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConnectionError {
    InvalidEndpoint,
    InvalidScope,
    InvalidRequestId,
    Node,
    Catalog,
    Timeout,
    /// The service requested a delay before another read.
    RetryAfter(Duration),
    InvalidQuery,
    UnknownSource,
    DisabledSource,
    ScopeMismatch,
}

impl fmt::Display for ConnectionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Feed connection failed: {self:?}")
    }
}

impl std::error::Error for ConnectionError {}

/// A validated node and its catalog. Connecting never starts a Feed request.
/// The account and profile are local scope labels, not authentication evidence.
#[derive(Clone)]
pub struct FeedConnection {
    node: RemoteNodeIdentity,
    scope: FeedScope,
    sources: BTreeMap<String, FeedSource>,
    catalog: Arc<FeedCatalog>,
}

/// Catalog entries retain disabled and redirect states for the source picker.
#[derive(Clone)]
pub struct FeedSource {
    pub id: String,
    pub name: String,
    /// The service has enabled this entry. Redirects still cannot be selected.
    pub enabled: bool,
    pub redirect: bool,
}

impl FeedSource {
    /// Whether this entry can be selected directly in the source picker.
    pub fn selectable(&self) -> bool {
        self.enabled && !self.redirect
    }
}

impl fmt::Debug for FeedConnection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedConnection")
            .field("scope", &self.scope)
            .field("source_count", &self.sources.len())
            .finish_non_exhaustive()
    }
}

impl FeedConnection {
    /// Returns the discovered endpoint and reported node ID. The host must
    /// establish trust independently of these values.
    pub fn node_identity(&self) -> &RemoteNodeIdentity {
        &self.node
    }

    /// Returns the local scope shared by Feed and History for this connection.
    pub fn scope(&self) -> &FeedScope {
        &self.scope
    }

    pub(super) fn endpoint(&self) -> &str {
        self.node.endpoint()
    }

    /// Compares the complete local scope, including the normalized endpoint,
    /// reported node, account and profile.
    pub(super) fn same_scope(&self, other: &Self) -> bool {
        self.scope == other.scope
    }

    /// Compare an editable endpoint using the same normalization as discovery.
    pub(super) fn matches_endpoint(&self, endpoint: &str) -> bool {
        crate::node_discovery::normalize_endpoint(endpoint)
            .is_ok_and(|endpoint| endpoint == self.node.endpoint())
    }

    /// Discovers the node and then reads its catalog at the same endpoint.
    /// The caller issues distinct nonzero request IDs for every operation.
    pub fn connect<T: RedirectFreeTransport>(
        transport: &mut T,
        endpoint: &str,
        account: &str,
        profile: &str,
        node_request_id: RequestId,
        catalog_request_id: RequestId,
    ) -> Result<Self, ConnectionError> {
        if !node_request_id.is_valid()
            || !catalog_request_id.is_valid()
            || node_request_id == catalog_request_id
        {
            return Err(ConnectionError::InvalidRequestId);
        }
        if !allowed_endpoint(endpoint) {
            return Err(ConnectionError::InvalidEndpoint);
        }
        // Validate local fields before sending the first request.
        if FeedScope::new("pending-node", account, profile).is_none() {
            return Err(ConnectionError::InvalidScope);
        }
        let node = discover_node(node_request_id, endpoint, transport)
            .map_err(|error| match error {
                NodeDiscoveryError::Transport(error) if is_timeout(&error) => {
                    ConnectionError::Timeout
                }
                _ => ConnectionError::Node,
            })?
            .identity()
            .clone();
        let scope = FeedScope::new(node.scope_key(), account, profile)
            .ok_or(ConnectionError::InvalidScope)?;
        let request = HttpRequest::get(
            catalog_request_id,
            format!("{}{SOURCES_PATH}", node.endpoint()),
        );
        let response = transport.send_without_redirects(request).map_err(|error| {
            if is_timeout(&error) {
                ConnectionError::Timeout
            } else {
                ConnectionError::Catalog
            }
        })?;
        if response.request_id != catalog_request_id {
            return Err(ConnectionError::Catalog);
        }
        let catalog = decode_sources(response).map_err(|_| ConnectionError::Catalog)?;
        if !valid_directory(&catalog) {
            return Err(ConnectionError::Catalog);
        }
        let classification = Arc::new(catalog::classify(&catalog.data));
        let sources = catalog
            .data
            .sources
            .into_iter()
            .map(|source| {
                let entry = FeedSource {
                    id: source.id.clone(),
                    name: source.name,
                    enabled: !source.disabled,
                    redirect: source.redirect_to.is_some(),
                };
                (source.id, entry)
            })
            .collect::<BTreeMap<_, _>>();
        Ok(Self {
            node,
            scope,
            sources,
            catalog: classification,
        })
    }

    /// Shares the validated directory's local filter metadata with the view.
    pub(super) fn shared_catalog(&self) -> Arc<FeedCatalog> {
        Arc::clone(&self.catalog)
    }

    /// Returns the validated catalog, including disabled and redirect entries.
    pub fn sources(&self) -> impl Iterator<Item = &FeedSource> {
        self.sources.values()
    }

    /// Builds an explicit query from enabled sources in this connection.
    pub fn query(
        &self,
        sources: impl IntoIterator<Item = String>,
        since_ms: Option<u64>,
        limit: usize,
    ) -> Result<FeedQuery, ConnectionError> {
        let sources: Vec<_> = sources
            .into_iter()
            .take(MAX_FEED_QUERY_SOURCES + 1)
            .collect();
        if sources.len() > MAX_FEED_QUERY_SOURCES {
            return Err(ConnectionError::InvalidQuery);
        }
        for source in &sources {
            let source = source.trim();
            let entry = self
                .sources
                .get(source)
                .ok_or(ConnectionError::UnknownSource)?;
            if !entry.enabled {
                return Err(ConnectionError::DisabledSource);
            }
            let known_redirect = canonical_batch_source_id(source) != source;
            if entry.redirect != known_redirect {
                return Err(ConnectionError::DisabledSource);
            }
        }
        let query = feed_query(self.scope.clone(), sources, since_ms, limit);
        self.check_query(&query)?;
        // Validate every wire batch before the query can be submitted.
        self.batch_requests(&query, RequestId::new(1))?;
        Ok(query)
    }

    /// Fetches a ticket belonging to this connection in sequential batches.
    /// The caller reserves a unique contiguous wire ID range starting at
    /// `request_id`, with one ID per batch. No partial list is returned.
    pub fn fetch<T: RedirectFreeTransport>(
        &self,
        transport: &mut T,
        ticket: &FeedTicket,
        request_id: RequestId,
    ) -> Result<Vec<ArticleObservation>, FeedProblem> {
        self.fetch_read(transport, ticket, request_id)
            .map(|read| read.observations)
    }

    /// Returns rows and source update metadata only after every batch succeeds.
    pub(super) fn fetch_read<T: RedirectFreeTransport>(
        &self,
        transport: &mut T,
        ticket: &FeedTicket,
        request_id: RequestId,
    ) -> Result<FeedRead, FeedProblem> {
        if self.check_query(ticket.query()).is_err() {
            return Err(FeedFailure::InvalidResponse.into());
        }
        let requests = self
            .batch_requests(ticket.query(), request_id)
            .map_err(|_| FeedProblem::from(FeedFailure::InvalidResponse))?;
        let multiple = requests.len() > 1;
        let mut requests = requests.into_iter();
        let mut read = FeedRead::default();
        while let Some((query, request)) = requests.next() {
            let id = request.request_id;
            let response = transport.send_without_redirects(request);
            let not_started = response.as_ref().err().is_some_and(is_deadline_elapsed);
            let result = response
                .map_err(|error| {
                    FeedProblem::from(if is_timeout(&error) {
                        FeedFailure::Timeout
                    } else {
                        FeedFailure::Transport
                    })
                })
                .and_then(|response| decode_feed_for_request(&query, &response, id));
            match result {
                Ok(batch) => {
                    read.observations.extend(batch.observations);
                    read.source_updates.extend(batch.source_updates);
                }
                Err(mut problem) => {
                    if not_started {
                        diagnostics::incomplete_batches(
                            &mut problem.sources,
                            &query,
                            query
                                .sources
                                .iter()
                                .cloned()
                                .chain(requests.flat_map(|(query, _)| query.sources)),
                            false,
                        );
                    } else if multiple || problem.failure == FeedFailure::Timeout {
                        let unverified =
                            !matches!(problem.failure, FeedFailure::Partial | FeedFailure::Stale)
                                || problem.sources.is_empty();
                        diagnostics::incomplete_batches(
                            &mut problem.sources,
                            &query,
                            requests.flat_map(|(query, _)| query.sources),
                            unverified,
                        );
                    }
                    return Err(problem);
                }
            }
        }
        Ok(read)
    }

    /// Prepare all bounded requests before sending any, including ID checks.
    fn batch_requests(
        &self,
        query: &FeedQuery,
        first_id: RequestId,
    ) -> Result<Vec<(FeedQuery, crate::HttpRequest)>, ConnectionError> {
        if !first_id.is_valid() {
            return Err(ConnectionError::InvalidRequestId);
        }
        let sources: Vec<_> = query.sources.iter().cloned().collect();
        sources
            .chunks(MAX_SOURCE_SELECTOR_COUNT)
            .enumerate()
            .map(|(index, sources)| {
                let id = first_id
                    .get()
                    .checked_add(index as u64)
                    .ok_or(ConnectionError::InvalidRequestId)?;
                let batch = FeedQuery {
                    scope: query.scope.clone(),
                    sources: sources.iter().cloned().collect(),
                    since_ms: query.since_ms,
                    limit: query.limit,
                };
                let request = build_source_batch_request(
                    RequestId::new(id),
                    self.node.endpoint(),
                    &query_batch_request(&batch),
                )
                .map_err(|_| ConnectionError::InvalidQuery)?;
                Ok((batch, request))
            })
            .collect()
    }

    fn check_query(&self, query: &FeedQuery) -> Result<(), ConnectionError> {
        if query.scope != self.scope {
            return Err(ConnectionError::ScopeMismatch);
        }
        if query.sources.is_empty()
            || query.sources.len() > MAX_FEED_QUERY_SOURCES
            || !(1..=30).contains(&query.limit)
            || query
                .since_ms
                .is_some_and(|ms| !(1..=8_640_000_000_000_000).contains(&ms))
        {
            return Err(ConnectionError::InvalidQuery);
        }
        for source in &query.sources {
            if canonical_batch_source_id(source) != source {
                return Err(ConnectionError::InvalidQuery);
            }
            match self.sources.get(source) {
                Some(entry) if entry.selectable() => {}
                Some(_) => return Err(ConnectionError::DisabledSource),
                None => return Err(ConnectionError::UnknownSource),
            }
        }
        Ok(())
    }
}

fn is_deadline_elapsed(error: &TransportError) -> bool {
    matches!(
        error,
        TransportError::Response(ResponseError::DeadlineElapsed { .. })
    )
}

fn is_timeout(error: &TransportError) -> bool {
    is_deadline_elapsed(error)
        || matches!(
            error,
            TransportError::Response(ResponseError::Network {
                kind: NetworkErrorKind::Timeout,
                ..
            })
        )
}

fn valid_directory(catalog: &siftivra_contract::SourcesResponse) -> bool {
    let sources = &catalog.data.sources;
    if !catalog.errors.is_empty()
        || sources.len() > MAX_CATALOG_SOURCES
        || catalog.meta.redirect_count != sources.iter().filter(|s| s.redirect_to.is_some()).count()
        || catalog.meta.disabled_count != sources.iter().filter(|s| s.disabled).count()
    {
        return false;
    }
    let entries: BTreeMap<_, _> = sources
        .iter()
        .map(|source| (source.id.as_str(), source))
        .collect();
    if sources.iter().any(|source| {
        source.redirect_to.as_deref().is_some_and(|target| {
            target == source.id
                || entries
                    .get(target)
                    .is_none_or(|entry| entry.redirect_to.is_some())
                || (canonical_batch_source_id(&source.id) != source.id
                    && canonical_batch_source_id(&source.id) != target)
        })
    }) {
        return false;
    }
    let mut columns = BTreeSet::new();
    catalog.data.columns.iter().all(|column| {
        let mut members = BTreeSet::new();
        columns.insert(column.id.as_str())
            && column
                .source_ids
                .iter()
                .all(|id| members.insert(id.as_str()) && entries.contains_key(id.as_str()))
    })
}

fn allowed_endpoint(endpoint: &str) -> bool {
    let Ok(url) = Url::parse(endpoint) else {
        return false;
    };
    if url.scheme() == "https" {
        return true;
    }
    if url.scheme() != "http" {
        return false;
    }
    url.host_str().is_some_and(|host| {
        host.eq_ignore_ascii_case("localhost")
            || host
                .trim_matches(['[', ']'])
                .parse::<IpAddr>()
                .is_ok_and(|ip| ip.is_loopback())
    })
}

#[cfg(test)]
mod tests;
