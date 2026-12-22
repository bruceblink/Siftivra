//! Bounded parsers for GitHub's official release and commit metadata.
//!
//! The parser accepts already downloaded JSON or Atom bytes. It does not make
//! HTTP requests and it does not interpret pagination, response status, cache
//! validators, redirects, or cancellation. Those behaviors belong to the
//! future HTTP adapter. Release and commit feeds intentionally have separate
//! parser identities so a caller cannot silently substitute one endpoint for
//! the other.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::url::canonical_url;
use crate::{
    CrawlBatch, CrawlDiagnostic, CrawlError, CrawlHealth, CrawlLimits, CrawlStatus, CrawledArticle,
    FeedFormat,
};

/// The independent GitHub feed schemas supported by this parser.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitHubFeedKind {
    ReleaseApi,
    CommitApi,
    ReleaseAtom,
    CommitAtom,
}

impl GitHubFeedKind {
    pub const fn format(self) -> FeedFormat {
        match self {
            Self::ReleaseApi => FeedFormat::GitHubReleaseApi,
            Self::CommitApi => FeedFormat::GitHubCommitApi,
            Self::ReleaseAtom => FeedFormat::GitHubReleaseAtom,
            Self::CommitAtom => FeedFormat::GitHubCommitAtom,
        }
    }

    pub const fn parser_version(self) -> &'static str {
        match self {
            Self::ReleaseApi => GITHUB_RELEASE_API_PARSER_VERSION,
            Self::CommitApi => GITHUB_COMMIT_API_PARSER_VERSION,
            Self::ReleaseAtom => GITHUB_RELEASE_ATOM_PARSER_VERSION,
            Self::CommitAtom => GITHUB_COMMIT_ATOM_PARSER_VERSION,
        }
    }

    const fn is_release(self) -> bool {
        matches!(self, Self::ReleaseApi | Self::ReleaseAtom)
    }

    const fn is_api(self) -> bool {
        matches!(self, Self::ReleaseApi | Self::CommitApi)
    }
}

/// Parser contract version for the GitHub releases REST endpoint.
pub const GITHUB_RELEASE_API_PARSER_VERSION: &str = "github-release-api-v1";
/// Parser contract version for the GitHub commits REST endpoint.
pub const GITHUB_COMMIT_API_PARSER_VERSION: &str = "github-commit-api-v1";
/// Parser contract version for the GitHub releases Atom endpoint.
pub const GITHUB_RELEASE_ATOM_PARSER_VERSION: &str = "github-release-atom-v1";
/// Parser contract version for the GitHub commits Atom endpoint.
pub const GITHUB_COMMIT_ATOM_PARSER_VERSION: &str = "github-commit-atom-v1";

/// Parses one official GitHub release or commit response according to `kind`.
pub fn parse_github(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
    kind: GitHubFeedKind,
) -> Result<CrawlBatch, CrawlError> {
    if kind.is_api() {
        github_json::parse_json(source_id, input, limits, kind)
    } else {
        github_atom::parse_atom(source_id, input, limits, kind)
    }
}

/// Parses a GitHub releases REST response.
pub fn parse_github_release_api(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    parse_github(source_id, input, limits, GitHubFeedKind::ReleaseApi)
}

/// Parses a GitHub commits REST response.
pub fn parse_github_commit_api(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    parse_github(source_id, input, limits, GitHubFeedKind::CommitApi)
}

/// Parses a GitHub releases Atom response.
pub fn parse_github_release_atom(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    parse_github(source_id, input, limits, GitHubFeedKind::ReleaseAtom)
}

/// Parses a GitHub commits Atom response.
pub fn parse_github_commit_atom(
    source_id: &str,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    parse_github(source_id, input, limits, GitHubFeedKind::CommitAtom)
}

#[path = "github_atom.rs"]
mod github_atom;
#[path = "github_json.rs"]
mod github_json;

fn github_url(raw: &str) -> Option<String> {
    let canonical = canonical_url(raw)?;
    let authority = canonical
        .strip_prefix("https://")?
        .split(['/', '?', '#'])
        .next()?;
    matches!(authority, "github.com" | "api.github.com").then_some(canonical)
}

fn append_article(
    article: CrawledArticle,
    item_index: usize,
    seen: &mut BTreeSet<String>,
    items: &mut Vec<CrawledArticle>,
    diagnostics: &mut Vec<CrawlDiagnostic>,
) {
    let key = article.canonical_key.clone();
    if seen.insert(key.clone()) {
        items.push(article);
    } else {
        diagnostics.push(CrawlDiagnostic::Duplicate {
            item_index,
            canonical_key: key,
        });
    }
}

fn make_batch(
    source_id: &str,
    kind: GitHubFeedKind,
    items: Vec<CrawledArticle>,
    diagnostics: Vec<CrawlDiagnostic>,
) -> CrawlBatch {
    let status = if items.is_empty() {
        CrawlStatus::Empty
    } else {
        CrawlStatus::Complete
    };
    let health = if items.is_empty() {
        CrawlHealth::Empty
    } else if diagnostics.is_empty() {
        CrawlHealth::Healthy
    } else {
        CrawlHealth::HealthyWithDiagnostics
    };
    CrawlBatch {
        source_id: source_id.to_owned(),
        format: kind.format(),
        parser_version: kind.parser_version(),
        status,
        health,
        items,
        diagnostics,
    }
}

fn check_input_size(input: &[u8], limits: CrawlLimits) -> Result<(), CrawlError> {
    if input.len() > limits.max_bytes {
        return Err(CrawlError::InputTooLarge {
            actual: input.len(),
            max: limits.max_bytes,
        });
    }
    Ok(())
}

fn validate_source_id(source_id: &str) -> Result<(), CrawlError> {
    if source_id.trim().is_empty()
        || source_id.encode_utf16().count() > 160
        || source_id
            .chars()
            .any(|character| character.is_control() || character.is_whitespace())
    {
        return Err(CrawlError::InvalidSourceId);
    }
    Ok(())
}

fn text_limit(limits: &CrawlLimits, contract_max: usize) -> usize {
    limits.max_text_utf16.min(contract_max)
}

fn check_depth(depth: usize, max: usize) -> Result<(), CrawlError> {
    if depth > max {
        return Err(CrawlError::DepthLimitExceeded { max });
    }
    Ok(())
}

fn check_json_depth(root: &Value, max: usize) -> Result<(), CrawlError> {
    let mut pending = vec![(root, 1_usize)];
    while let Some((value, depth)) = pending.pop() {
        if depth > max {
            return Err(CrawlError::DepthLimitExceeded { max });
        }
        let child_depth = depth.saturating_add(1);
        match value {
            Value::Array(items) => pending.extend(items.iter().map(|item| (item, child_depth))),
            Value::Object(fields) => {
                pending.extend(fields.values().map(|item| (item, child_depth)))
            }
            Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
        }
    }
    Ok(())
}

fn local_name(value: &str) -> String {
    value
        .rsplit(':')
        .next()
        .unwrap_or(value)
        .to_ascii_lowercase()
}

fn first_line(message: &str) -> &str {
    message.split(['\r', '\n']).next().unwrap_or(message)
}
