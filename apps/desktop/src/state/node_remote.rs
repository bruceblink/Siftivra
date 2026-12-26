//! Discovers the reported node before reading its data on the same transport.
//! The service does not attach node IDs to data responses, so this cannot
//! detect a node change during a request or replacement with the same ID.

use siftivra_api::ArticleEventRequest;
use siftivra_api::{
    DiscoveredNode, NodeDiscoveryError, RemoteNodeIdentity, RequestId, ResponseError,
    TransportError, UreqTransport, discover_node,
};
use siftivra_contract::ArticleEventPage;

use crate::feed::{ALL_SOURCES, REMOTE_HISTORY_EVENT_REQUEST_ID};
use crate::feed::{
    SourceCatalog, load_remote_catalog_for_request,
    load_remote_items_for_sources_since_with_transport,
};
use crate::history_event::{HistoryEventLoadError, load_remote_history_event_with_transport};
use crate::remote_feed_result::{BatchFailure, FeedLoadError, RemoteFeedResult};

pub(crate) struct NodeFeed {
    pub(crate) node: RemoteNodeIdentity,
    pub(crate) catalog: Option<SourceCatalog>,
    pub(crate) result: RemoteFeedResult,
}

pub(crate) enum NodeFeedError {
    Request(String),
    Batch {
        node: RemoteNodeIdentity,
        failure: BatchFailure,
    },
}

impl From<String> for NodeFeedError {
    fn from(message: String) -> Self {
        Self::Request(message)
    }
}

impl From<&str> for NodeFeedError {
    fn from(message: &str) -> Self {
        Self::Request(message.to_owned())
    }
}

pub(crate) fn discover(
    request_id: RequestId,
    endpoint: &str,
    transport: &mut UreqTransport,
) -> Result<DiscoveredNode, String> {
    discover_node(request_id, endpoint, transport).map_err(|error| match error {
        NodeDiscoveryError::Transport(TransportError::Response(
            retry @ ResponseError::RetryAfter { .. },
        )) => format!("remote request deferred: {retry}"),
        _ => format!("node discovery failed: {error}"),
    })
}

/// A changed node must use its own directory, including when it is empty.
pub(super) fn load_feed(
    request_id: RequestId,
    endpoint: &str,
    known_directory: Option<RemoteNodeIdentity>,
    displayed_selection: Option<(RemoteNodeIdentity, String)>,
    source_ids: Vec<String>,
    since_ms: Option<u64>,
    transport: &mut UreqTransport,
) -> Result<NodeFeed, NodeFeedError> {
    let discovered = discover(request_id, endpoint, transport)?;
    let node = discovered.identity().clone();
    let catalog = if known_directory.as_ref() == Some(&node) {
        None
    } else {
        Some(load_remote_catalog_for_request(
            node.endpoint(),
            request_id,
            transport,
        )?)
    };
    let ids = match &catalog {
        Some(sources) => {
            let sources = sources.options();
            let selected = displayed_selection
                .as_ref()
                .and_then(|(displayed, selected)| {
                    (displayed == &node
                        && selected != ALL_SOURCES
                        && sources.iter().any(|source| &source.id == selected))
                    .then_some(selected.clone())
                });
            selected.map_or_else(
                || sources.iter().map(|source| source.id.clone()).collect(),
                |id| vec![id],
            )
        }
        None => source_ids,
    };
    // An empty catalog is a valid result and requires no batch request.
    let result = if ids.is_empty() {
        RemoteFeedResult::Complete(Vec::new())
    } else {
        load_remote_items_for_sources_since_with_transport(
            node.endpoint(),
            &ids,
            since_ms,
            transport,
        )
        .map_err(|error| match error {
            FeedLoadError::Request(message) => NodeFeedError::Request(message),
            FeedLoadError::Batch(failure) => NodeFeedError::Batch {
                node: node.clone(),
                failure,
            },
        })?
    };
    Ok(NodeFeed {
        node,
        catalog,
        result,
    })
}

/// A cursor belongs to the node that supplied its search result.
pub(crate) fn load_history_event(
    endpoint: &str,
    expected: Option<&RemoteNodeIdentity>,
    request: &ArticleEventRequest,
    transport: &mut UreqTransport,
) -> Result<ArticleEventPage, HistoryEventLoadError> {
    let expected = expected.ok_or_else(|| {
        HistoryEventLoadError::Request("history node is unavailable; search again".into())
    })?;
    let discovered = discover(REMOTE_HISTORY_EVENT_REQUEST_ID, endpoint, transport)
        .map_err(HistoryEventLoadError::Request)?;
    if discovered.identity() != expected || !discovered.supports_events() {
        return Err(HistoryEventLoadError::Request(
            "history node or event capability changed; search again".into(),
        ));
    }
    load_remote_history_event_with_transport(expected.endpoint(), request, transport)
}
