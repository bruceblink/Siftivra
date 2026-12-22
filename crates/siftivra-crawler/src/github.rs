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

/// The public host used by GitHub's REST API.
pub const GITHUB_API_HOST: &str = "api.github.com";
/// The public host used by GitHub's Atom feeds.
pub const GITHUB_WEB_HOST: &str = "github.com";
/// GitHub's documented maximum REST page size.
pub const GITHUB_MAX_PAGE_SIZE: u16 = 100;
/// A conservative default page size for low-frequency metadata reads.
pub const GITHUB_DEFAULT_PAGE_SIZE: u16 = 30;

/// Errors raised while constructing a GitHub request descriptor or combining
/// already parsed pages. No variant performs network I/O or changes registry
/// state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum GitHubRequestError {
    InvalidRepositoryPart { field: &'static str },
    InvalidPage,
    PageSizeOutOfRange { page_size: u16 },
    AtomDoesNotSupportPagination,
    SourceMismatch,
    EndpointKindMismatch,
    ItemLimitExceeded { max: usize },
}

impl std::fmt::Display for GitHubRequestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRepositoryPart { field } => {
                write!(formatter, "GitHub repository {field} is invalid")
            }
            Self::InvalidPage => formatter.write_str("GitHub page must be at least one"),
            Self::PageSizeOutOfRange { page_size } => write!(
                formatter,
                "GitHub page size {page_size} is outside 1..={GITHUB_MAX_PAGE_SIZE}"
            ),
            Self::AtomDoesNotSupportPagination => {
                formatter.write_str("GitHub Atom feeds do not support API pagination")
            }
            Self::SourceMismatch => formatter.write_str("GitHub page source identity differs"),
            Self::EndpointKindMismatch => formatter.write_str("GitHub page endpoint kind differs"),
            Self::ItemLimitExceeded { max } => {
                write!(formatter, "combined GitHub pages exceed {max} items")
            }
        }
    }
}

impl std::error::Error for GitHubRequestError {}

/// A validated `owner/repository` identity used by a GitHub endpoint.
///
/// The identity is deliberately kept separate from an endpoint kind. This
/// prevents release and commit requests from silently sharing parser state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GitHubRepository {
    owner: String,
    name: String,
}

impl GitHubRepository {
    /// Creates a repository identity from two path-safe GitHub segments.
    pub fn new(
        owner: impl Into<String>,
        name: impl Into<String>,
    ) -> Result<Self, GitHubRequestError> {
        let owner = owner.into();
        let name = name.into();
        validate_repository_part(&owner, "owner")?;
        validate_repository_part(&name, "name")?;
        Ok(Self { owner, name })
    }

    pub fn owner(&self) -> &str {
        &self.owner
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

/// A first-party GitHub endpoint identity. Release and commit endpoints are
/// independent even when they use the same repository.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GitHubEndpointKind {
    ReleaseApi,
    CommitApi,
    ReleaseAtom,
    CommitAtom,
}

impl GitHubEndpointKind {
    pub const fn feed_kind(self) -> GitHubFeedKind {
        match self {
            Self::ReleaseApi => GitHubFeedKind::ReleaseApi,
            Self::CommitApi => GitHubFeedKind::CommitApi,
            Self::ReleaseAtom => GitHubFeedKind::ReleaseAtom,
            Self::CommitAtom => GitHubFeedKind::CommitAtom,
        }
    }

    pub const fn host(self) -> &'static str {
        match self {
            Self::ReleaseApi | Self::CommitApi => GITHUB_API_HOST,
            Self::ReleaseAtom | Self::CommitAtom => GITHUB_WEB_HOST,
        }
    }

    pub const fn supports_pagination(self) -> bool {
        matches!(self, Self::ReleaseApi | Self::CommitApi)
    }

    pub const fn endpoint_id(self) -> &'static str {
        match self {
            Self::ReleaseApi => "github-release-api",
            Self::CommitApi => "github-commit-api",
            Self::ReleaseAtom => "github-release-atom",
            Self::CommitAtom => "github-commit-atom",
        }
    }
}

/// A validated, deterministic request description. The descriptor only builds
/// a URL and parser identity; a transport must apply its own rights, redirect,
/// deadline and response-size policy before opening a socket.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GitHubPageRequest {
    repository: GitHubRepository,
    kind: GitHubEndpointKind,
    page: Option<u16>,
    page_size: Option<u16>,
}

impl GitHubPageRequest {
    pub fn first(
        repository: GitHubRepository,
        kind: GitHubEndpointKind,
        page_size: u16,
    ) -> Result<Self, GitHubRequestError> {
        if !kind.supports_pagination() {
            if page_size != GITHUB_DEFAULT_PAGE_SIZE {
                return Err(GitHubRequestError::AtomDoesNotSupportPagination);
            }
            return Ok(Self {
                repository,
                kind,
                page: None,
                page_size: None,
            });
        }
        validate_page_size(page_size)?;
        Ok(Self {
            repository,
            kind,
            page: Some(1),
            page_size: Some(page_size),
        })
    }

    pub fn next_page(&self) -> Result<Self, GitHubRequestError> {
        let Some(page) = self.page else {
            return Err(GitHubRequestError::AtomDoesNotSupportPagination);
        };
        let next = page.checked_add(1).ok_or(GitHubRequestError::InvalidPage)?;
        Ok(Self {
            repository: self.repository.clone(),
            kind: self.kind,
            page: Some(next),
            page_size: self.page_size,
        })
    }

    pub fn repository(&self) -> &GitHubRepository {
        &self.repository
    }

    pub const fn kind(&self) -> GitHubEndpointKind {
        self.kind
    }

    pub const fn page(&self) -> Option<u16> {
        self.page
    }

    pub const fn page_size(&self) -> Option<u16> {
        self.page_size
    }

    /// Builds the canonical HTTPS URL for this request descriptor.
    pub fn url(&self) -> String {
        let path = match self.kind {
            GitHubEndpointKind::ReleaseApi => "releases",
            GitHubEndpointKind::CommitApi => "commits",
            GitHubEndpointKind::ReleaseAtom => "releases.atom",
            GitHubEndpointKind::CommitAtom => "commits.atom",
        };
        let mut url = format!(
            "https://{}/{}/{}/{}",
            self.kind.host(),
            self.repository.owner(),
            self.repository.name(),
            path
        );
        if let (Some(page), Some(page_size)) = (self.page, self.page_size) {
            url.push_str(&format!("?page={page}&per_page={page_size}"));
        }
        url
    }
}

fn validate_repository_part(value: &str, field: &'static str) -> Result<(), GitHubRequestError> {
    if value.is_empty()
        || value.encode_utf16().count() > 100
        || value.chars().any(|character| {
            !(character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.'))
        })
    {
        return Err(GitHubRequestError::InvalidRepositoryPart { field });
    }
    Ok(())
}

fn validate_page_size(page_size: u16) -> Result<(), GitHubRequestError> {
    if !(1..=GITHUB_MAX_PAGE_SIZE).contains(&page_size) {
        return Err(GitHubRequestError::PageSizeOutOfRange { page_size });
    }
    Ok(())
}

/// Combines already parsed pages without performing I/O or reordering items.
///
/// The caller supplies pages in request order. Release and commit page batches
/// cannot be merged, and a page from another source identity is rejected. The
/// generic crawl limit remains the final bound for the combined result.
pub fn merge_github_pages(
    source_id: &str,
    kind: GitHubFeedKind,
    pages: &[CrawlBatch],
    limits: CrawlLimits,
) -> Result<CrawlBatch, GitHubRequestError> {
    let mut items = Vec::new();
    let mut diagnostics = Vec::new();
    let mut seen = BTreeSet::new();
    let mut input_offset = 0_usize;
    for page in pages {
        if page.source_id != source_id {
            return Err(GitHubRequestError::SourceMismatch);
        }
        if page.format != kind.format() || page.parser_version != kind.parser_version() {
            return Err(GitHubRequestError::EndpointKindMismatch);
        }
        let page_span = page
            .diagnostics
            .iter()
            .map(diagnostic_index)
            .max()
            .unwrap_or(0)
            .max(page.items.len());
        if input_offset.saturating_add(page_span) > limits.max_items {
            return Err(GitHubRequestError::ItemLimitExceeded {
                max: limits.max_items,
            });
        }
        for (item_index, article) in page.items.iter().cloned().enumerate() {
            append_article(
                article,
                input_offset + item_index,
                &mut seen,
                &mut items,
                &mut diagnostics,
            );
        }
        for diagnostic in &page.diagnostics {
            diagnostics.push(offset_diagnostic(diagnostic, input_offset));
        }
        input_offset = input_offset.saturating_add(page_span);
    }
    Ok(make_batch(source_id, kind, items, diagnostics))
}

fn diagnostic_index(diagnostic: &CrawlDiagnostic) -> usize {
    match diagnostic {
        CrawlDiagnostic::Duplicate { item_index, .. }
        | CrawlDiagnostic::Skipped { item_index, .. } => item_index.saturating_add(1),
    }
}

fn offset_diagnostic(diagnostic: &CrawlDiagnostic, offset: usize) -> CrawlDiagnostic {
    match diagnostic {
        CrawlDiagnostic::Duplicate {
            item_index,
            canonical_key,
        } => CrawlDiagnostic::Duplicate {
            item_index: item_index.saturating_add(offset),
            canonical_key: canonical_key.clone(),
        },
        CrawlDiagnostic::Skipped { item_index, reason } => CrawlDiagnostic::Skipped {
            item_index: item_index.saturating_add(offset),
            reason,
        },
    }
}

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
