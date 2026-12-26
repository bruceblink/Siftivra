//! Source status and update times accepted with a complete Feed result.

use std::collections::BTreeMap;

use super::ArticleObservation;

/// Successful source states returned by the service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedSourceStatus {
    Fetched,
    Cached,
    Empty,
}

/// The service's source update time, normalized to milliseconds when known.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FeedSourceUpdate {
    pub status: FeedSourceStatus,
    pub updated_at_ms: Option<u64>,
}

/// One complete read, including sources that returned no articles.
#[derive(Debug, Default, Eq, PartialEq)]
pub struct FeedRead {
    pub observations: Vec<ArticleObservation>,
    pub source_updates: BTreeMap<String, FeedSourceUpdate>,
}
