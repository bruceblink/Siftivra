//! Bounded, read-only RSS and Atom parsing.
//!
//! This crate does not perform network I/O. A caller supplies an already
//! bounded XML response and receives validated `NewsItem` values plus parser
//! diagnostics. HTTP scheduling, permissions, redirects, conditional requests,
//! and retry policy are separate adapter concerns.
#![forbid(unsafe_code)]

mod backoff;
mod contract_projection;
mod evidence;
mod feed_choice;
mod github;
mod hackernews;
mod hackernews_source;
mod http_adapter;
mod parser;
mod retry_after;
mod rust_blog;
mod scheduler;
mod source_catalog;
mod source_registry;
mod url;

use serde_json::Value;
use siftivra_contract::NewsItem;

pub use contract_projection::{
    MAX_PROJECTED_SOURCE_ITEMS, ProjectionError, project_source_items_response,
    project_source_response, project_source_responses,
};
pub use evidence::{Estimate, ReviewError, ReviewOutcome, SourcePool};
pub use feed_choice::{FeedChoice, FeedChoices};
pub use github::{
    GITHUB_API_HOST, GITHUB_COMMIT_API_PARSER_VERSION, GITHUB_COMMIT_ATOM_PARSER_VERSION,
    GITHUB_DEFAULT_PAGE_SIZE, GITHUB_MAX_PAGE_SIZE, GITHUB_RELEASE_API_PARSER_VERSION,
    GITHUB_RELEASE_ATOM_PARSER_VERSION, GITHUB_WEB_HOST, GitHubEndpointKind, GitHubFeedKind,
    GitHubPageRequest, GitHubRepository, GitHubRequestError, merge_github_pages, parse_github,
    parse_github_commit_api, parse_github_commit_atom, parse_github_release_api,
    parse_github_release_atom,
};
pub use hackernews::parse_hackernews;
pub use hackernews_source::{
    HACKERNEWS_API_BASE_URL, HACKERNEWS_ITEM_ENDPOINT_ID, HACKERNEWS_SOURCE_ID,
    HACKERNEWS_STORY_IDS_PARSER_VERSION, HACKERNEWS_TOPSTORIES_ENDPOINT_ID, HackerNewsEndpoint,
    HackerNewsRequestPlan, HackerNewsStoryIds, parse_hackernews_item_responses,
    parse_hackernews_story_ids,
};
pub use http_adapter::{
    CrawlerEndpoint, CrawlerHttpResponse, CrawlerOutcome, CrawlerRequestPolicy,
    CrawlerResponseHeaders, CrawlerSourceKind, CrawlerState, DEFAULT_MIN_INTERVAL,
    DEFAULT_REQUEST_DEADLINE, DEFAULT_RESPONSE_BODY_LIMIT, EndpointError, RedirectHop,
    RedirectPolicy, RedirectRejection, ResponseRejection, ResponseValidators, RetryAfter,
    TransportStatus, UnreachableReason, apply_response,
};
pub use parser::{parse_feed, parse_local_feed};
pub use rust_blog::{RustBlogFeed, parse_rust_blog};
pub use scheduler::{CrawlLease, CrawlerScheduler, SchedulerError};
pub use source_catalog::{
    ReviewedEndpointDefinition, ReviewedEndpointKind, SourceCatalogError, catalog_is_reviewed_only,
    reviewed_source_catalog,
};
pub use source_registry::{
    RegistryError, SourceEndpointPolicy, SourcePolicy, SourceRegistry, SourceRightsStatus,
    SubscriptionState,
};

/// The parser contract version persisted with a crawl result.
pub const PARSER_VERSION: &str = "rss-atom-v1";
/// Parser contract version for the official Hacker News story endpoint.
pub const HACKERNEWS_PARSER_VERSION: &str = "hackernews-api-v1";
/// Feed syntax recognized by the parser.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedFormat {
    Rss2,
    Atom,
    HackerNewsApi,
    GitHubReleaseApi,
    GitHubCommitApi,
    GitHubReleaseAtom,
    GitHubCommitAtom,
}

/// Bounds applied before a parser can emit data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CrawlLimits {
    pub max_bytes: usize,
    pub max_items: usize,
    pub max_text_utf16: usize,
    pub max_depth: usize,
}

impl Default for CrawlLimits {
    fn default() -> Self {
        Self {
            max_bytes: 2 * 1024 * 1024,
            max_items: 100,
            max_text_utf16: 8_192,
            max_depth: 32,
        }
    }
}

/// A normalized article before it is reduced into a feed snapshot.
#[derive(Clone, Debug, PartialEq)]
pub struct CrawledArticle {
    pub source_id: String,
    pub item: NewsItem,
    pub canonical_key: String,
    pub summary: Option<String>,
    /// Optional author metadata supplied by a source adapter.
    pub author: Option<String>,
    /// Optional source-specific descendant count, such as Hacker News comments.
    pub descendants: Option<u64>,
}

impl CrawledArticle {
    pub fn id(&self) -> &str {
        self.item.id.as_str().unwrap_or_default()
    }
}

/// Non-fatal diagnostics retained alongside a successful parse.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CrawlDiagnostic {
    Duplicate {
        item_index: usize,
        canonical_key: String,
    },
    Skipped {
        item_index: usize,
        reason: &'static str,
    },
}

/// The result status after all entries were validated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrawlStatus {
    Complete,
    Empty,
}

/// Health of a successful parser result. Rejected input is represented by
/// [`CrawlError`] and never returns a batch with a misleading health value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrawlHealth {
    Healthy,
    HealthyWithDiagnostics,
    Empty,
}

/// A bounded parser result. Empty is a valid result; malformed entries fail
/// the whole batch so callers cannot silently advance a cursor over bad data.
#[derive(Clone, Debug, PartialEq)]
pub struct CrawlBatch {
    pub source_id: String,
    pub format: FeedFormat,
    pub parser_version: &'static str,
    pub status: CrawlStatus,
    pub health: CrawlHealth,
    pub items: Vec<CrawledArticle>,
    pub diagnostics: Vec<CrawlDiagnostic>,
}

/// Errors that prevent a safe crawl result from being emitted.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CrawlError {
    InputTooLarge {
        actual: usize,
        max: usize,
    },
    InvalidSourceId,
    MalformedXml(String),
    MalformedJson(String),
    UnsupportedFormat,
    ItemLimitExceeded {
        max: usize,
    },
    DepthLimitExceeded {
        max: usize,
    },
    MissingField {
        item_index: usize,
        field: &'static str,
    },
    FieldTooLong {
        item_index: usize,
        field: &'static str,
        max: usize,
    },
    InvalidUrl {
        item_index: usize,
    },
    InvalidItem {
        item_index: usize,
        message: String,
    },
}

impl std::fmt::Display for CrawlError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InputTooLarge { actual, max } => {
                write!(
                    formatter,
                    "crawler input is {actual} bytes; maximum is {max}"
                )
            }
            Self::InvalidSourceId => formatter.write_str("source id is invalid"),
            Self::MalformedXml(message) => write!(formatter, "malformed feed XML: {message}"),
            Self::MalformedJson(message) => write!(formatter, "malformed crawler JSON: {message}"),
            Self::UnsupportedFormat => formatter.write_str("feed root is not RSS or Atom"),
            Self::ItemLimitExceeded { max } => {
                write!(formatter, "feed contains more than {max} items")
            }
            Self::DepthLimitExceeded { max } => {
                write!(formatter, "feed XML exceeds depth limit {max}")
            }
            Self::MissingField { item_index, field } => {
                write!(formatter, "item {item_index} is missing {field}")
            }
            Self::FieldTooLong {
                item_index,
                field,
                max,
            } => {
                write!(
                    formatter,
                    "item {item_index} field {field} exceeds {max} UTF-16 units"
                )
            }
            Self::InvalidUrl { item_index } => {
                write!(formatter, "item {item_index} URL is invalid")
            }
            Self::InvalidItem {
                item_index,
                message,
            } => {
                write!(formatter, "item {item_index} is invalid: {message}")
            }
        }
    }
}

impl std::error::Error for CrawlError {}

/// The JSON value used for an optional publication date.
pub(crate) fn date_value(value: Option<String>) -> Option<Value> {
    value.map(Value::String)
}

#[cfg(test)]
mod github_tests;
#[cfg(test)]
mod hackernews_source_tests;
#[cfg(test)]
mod http_adapter_tests;
#[cfg(test)]
mod scheduler_tests;
#[cfg(test)]
mod source_registry_tests;
#[cfg(test)]
mod tests;
