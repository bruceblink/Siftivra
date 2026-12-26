//! Transport ports and deterministic LatestNews HTTP adapters.
//!
//! Native callers can opt into [`UreqTransport`] explicitly. The adapter does
//! not create a request until [`HttpTransport::send`] is called; fixture callers
//! and the desktop default therefore remain offline.
#![forbid(unsafe_code)]

mod errors;
mod fixture;
mod history_client;
mod history_request;
mod native;
mod node_discovery;
mod protocol;
mod service_retry;
mod source_request;
pub mod vnext_feed;

pub use errors::{
    HttpTransport, NetworkErrorKind, RedirectFreeTransport, RequestError, ResponseError,
    TransportError,
};
pub use fixture::{FixtureResponse, FixtureTransport};
pub use history_client::{HistoryClient, HistoryClientError};
pub use history_request::{
    HistoryRequestError, build_article_event_request, build_article_search_request,
};
pub use native::UreqTransport;
pub use node_discovery::{
    DiscoveredNode, NodeDiscoveryError, RemoteNodeIdentity, build_node_request, discover_node,
};
pub use protocol::{
    ARTICLE_SEARCH_PATH, BATCH_PATH, DEFAULT_REQUEST_TIMEOUT, DEFAULT_RESPONSE_BODY_LIMIT,
    DecodeError, EVENTS_PATH, FIXTURE_BASE_URL, HttpMethod, HttpRequest, HttpResponse, NODE_PATH,
    RequestId, SOURCES_PATH, decode_article_event, decode_article_event_page,
    decode_article_search, decode_article_search_page, decode_batch, decode_batch_for_request,
    decode_node, decode_source_items, decode_source_items_for_request, decode_sources,
};
pub use service_retry::ServiceRetryDelays;
pub use siftivra_contract::{
    ArticleEventPage, ArticleEventPageRow, ArticleEventRequest, ArticleSearchPage,
    ArticleSearchRequest, SourceBatchRequest, SourceItemsRequest,
};
pub use source_request::{
    SourceRequestError, build_source_batch_request, build_source_items_request,
};
