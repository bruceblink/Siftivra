//! Discovery of the public LatestNews node and its declared identity.
//!
//! The node ID is supplied by the service and is not authenticated. The scope
//! key separates reported identities and endpoints, but cannot detect a service
//! replacement that reuses the same ID.

use std::error::Error;
use std::fmt;

use sha2::{Digest, Sha256};
use url::Url;

use crate::errors::{RedirectFreeTransport, TransportError};
use crate::protocol::{
    ARTICLE_SEARCH_PATH, BATCH_PATH, DecodeError, EVENTS_PATH, HttpRequest, NODE_PATH, RequestId,
    SOURCES_PATH, decode_node,
};

const MAX_ENDPOINT_LENGTH: usize = 2_048;
const MAX_NODE_ID_UTF16: usize = 160;
const SCOPE_PREFIX: &str = "latestnews-node-v1:";
const HEX: &[u8; 16] = b"0123456789abcdef";

/// A bounded identity for one reported node at one endpoint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RemoteNodeIdentity {
    endpoint: String,
    node_id: String,
}

impl RemoteNodeIdentity {
    /// Creates a stable identity from a canonical HTTP(S) base URL and a node ID.
    /// Neither value establishes that the remote service is trustworthy.
    pub fn new(endpoint: &str, node_id: &str) -> Result<Self, NodeDiscoveryError> {
        let endpoint = normalize_endpoint(endpoint)?;
        if node_id.is_empty()
            || node_id.encode_utf16().count() > MAX_NODE_ID_UTF16
            || node_id
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace())
        {
            return Err(NodeDiscoveryError::InvalidNodeId);
        }
        Ok(Self {
            endpoint,
            node_id: node_id.to_owned(),
        })
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    /// Returns a bounded storage key. Length prefixes distinguish the fields.
    pub fn scope_key(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(b"siftivra/latestnews-node/v1\0");
        for field in [&self.endpoint, &self.node_id] {
            hash.update((field.len() as u64).to_be_bytes());
            hash.update(field.as_bytes());
        }
        let digest = hash.finalize();
        let mut key = String::with_capacity(SCOPE_PREFIX.len() + 64);
        key.push_str(SCOPE_PREFIX);
        for byte in digest {
            key.push(HEX[(byte >> 4) as usize] as char);
            key.push(HEX[(byte & 15) as usize] as char);
        }
        key
    }
}

/// The validated discovery result and the optional event capability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DiscoveredNode {
    identity: RemoteNodeIdentity,
    supports_events: bool,
}

impl DiscoveredNode {
    pub fn identity(&self) -> &RemoteNodeIdentity {
        &self.identity
    }

    pub fn supports_events(&self) -> bool {
        self.supports_events
    }
}

/// Failures during node discovery. Display messages omit caller and response data.
#[derive(Debug)]
pub enum NodeDiscoveryError {
    InvalidRequestId,
    InvalidBaseUrl,
    InvalidNodeId,
    InvalidManifest,
    ResponseIdentityMismatch,
    Transport(TransportError),
    Decode(DecodeError),
}

impl fmt::Display for NodeDiscoveryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRequestId => formatter.write_str("node request id is reserved"),
            Self::InvalidBaseUrl => {
                formatter.write_str("node endpoint must be an HTTP(S) base URL")
            }
            Self::InvalidNodeId => formatter.write_str("node identity is invalid"),
            Self::InvalidManifest => {
                formatter.write_str("node manifest paths or errors are invalid")
            }
            Self::ResponseIdentityMismatch => {
                formatter.write_str("node response request id does not match")
            }
            Self::Transport(_) => formatter.write_str("node transport request failed"),
            Self::Decode(DecodeError::UnexpectedStatus { status, .. }) => {
                write!(formatter, "node service returned HTTP {status}")
            }
            Self::Decode(_) => formatter.write_str("node response validation failed"),
        }
    }
}

impl Error for NodeDiscoveryError {}

/// Builds the fixed node discovery request without reading advertised URLs.
pub fn build_node_request(
    request_id: RequestId,
    endpoint: &str,
) -> Result<HttpRequest, NodeDiscoveryError> {
    if !request_id.is_valid() {
        return Err(NodeDiscoveryError::InvalidRequestId);
    }
    let endpoint = normalize_endpoint(endpoint)?;
    Ok(HttpRequest::get(
        request_id,
        format!("{endpoint}{NODE_PATH}"),
    ))
}

/// Discovers a node with a redirect-free request. The manifest's advertised
/// paths are checked against this client's fixed paths and are never fetched.
pub fn discover_node<T: RedirectFreeTransport>(
    request_id: RequestId,
    endpoint: &str,
    transport: &mut T,
) -> Result<DiscoveredNode, NodeDiscoveryError> {
    let request = build_node_request(request_id, endpoint)?;
    let response = transport
        .send_without_redirects(request)
        .map_err(NodeDiscoveryError::Transport)?;
    if response.request_id != request_id {
        return Err(NodeDiscoveryError::ResponseIdentityMismatch);
    }
    let manifest = decode_node(response).map_err(NodeDiscoveryError::Decode)?;
    let paths = &manifest.data.endpoints;
    if !manifest.errors.is_empty()
        || manifest.data.api_base_path != "/api"
        || [
            ("node", NODE_PATH),
            ("sources", SOURCES_PATH),
            ("sourceBatch", BATCH_PATH),
            ("articleSearch", ARTICLE_SEARCH_PATH),
        ]
        .iter()
        .any(|(key, path)| paths.get(*key).map(String::as_str) != Some(*path))
        || paths
            .get("articleEvent")
            .is_some_and(|path| path != &format!("{EVENTS_PATH}/{{eventId}}"))
    {
        return Err(NodeDiscoveryError::InvalidManifest);
    }
    Ok(DiscoveredNode {
        identity: RemoteNodeIdentity::new(endpoint, &manifest.data.node.id)?,
        supports_events: paths.contains_key("articleEvent"),
    })
}

pub(crate) fn normalize_endpoint(endpoint: &str) -> Result<String, NodeDiscoveryError> {
    let Some((_, authority_and_path)) = endpoint.split_once("://") else {
        return Err(NodeDiscoveryError::InvalidBaseUrl);
    };
    let authority = authority_and_path
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default();
    if endpoint.len() > MAX_ENDPOINT_LENGTH
        || endpoint
            .chars()
            .any(|ch| ch.is_control() || ch.is_whitespace())
        || endpoint.contains('\\')
        || authority.is_empty()
        || authority.contains('@')
    {
        return Err(NodeDiscoveryError::InvalidBaseUrl);
    }
    let url = Url::parse(endpoint).map_err(|_| NodeDiscoveryError::InvalidBaseUrl)?;
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return Err(NodeDiscoveryError::InvalidBaseUrl);
    }
    let base_url = url.as_str().trim_end_matches('/').to_owned();
    if base_url.len() > MAX_ENDPOINT_LENGTH {
        return Err(NodeDiscoveryError::InvalidBaseUrl);
    }
    Ok(base_url)
}
