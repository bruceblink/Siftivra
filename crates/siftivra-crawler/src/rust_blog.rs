//! Rust Blog source policy and bounded metadata adapter.
//!
//! The generic RSS/Atom parser deliberately accepts many feeds. This module
//! adds the source-specific rules for the official Rust Blog endpoints: only
//! the documented feed paths are constructed, every article must link back to
//! `blog.rust-lang.org`, and descriptions/content are removed before the batch
//! leaves the source boundary. The adapter is pure and never opens a socket.

use crate::url::canonical_url;
use crate::{
    CrawlBatch, CrawlError, CrawlLimits, CrawlerEndpoint, CrawlerSourceKind, FeedFormat, parse_feed,
};

const RUST_BLOG_HOST: &str = "blog.rust-lang.org";
const RUST_BLOG_BASE_URL: &str = "https://blog.rust-lang.org";

/// Official Rust Blog feeds supported by the source adapter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RustBlogFeed {
    /// The main public Rust Blog feed.
    Main,
    /// The Inside Rust feed.
    InsideRust,
    /// A documented tag feed such as `/tags/async/feed.xml`.
    Tag(String),
}

impl RustBlogFeed {
    /// Creates a tag feed from a URL-safe slug.
    ///
    /// Slugs are deliberately narrower than a generic URL path. This keeps
    /// endpoint identity stable and prevents callers from smuggling a second
    /// host, query, or path segment into the source URL.
    pub fn tag(slug: impl Into<String>) -> Result<Self, CrawlError> {
        let slug = slug.into();
        if is_valid_tag_slug(&slug) {
            Ok(Self::Tag(slug))
        } else {
            Err(CrawlError::InvalidItem {
                item_index: 0,
                message: "Rust Blog tag slug must use lowercase ASCII letters, digits, or hyphens"
                    .to_owned(),
            })
        }
    }

    /// Stable source identity used in `CrawlBatch` and the feed reducer.
    pub fn source_id(&self) -> String {
        match self {
            Self::Main => "rust-blog".to_owned(),
            Self::InsideRust => "rust-blog-inside-rust".to_owned(),
            Self::Tag(slug) => format!("rust-blog-tag-{slug}"),
        }
    }

    /// Stable endpoint identity used by the source registry.
    pub fn endpoint_id(&self) -> String {
        match self {
            Self::Main => "main-feed".to_owned(),
            Self::InsideRust => "inside-rust-feed".to_owned(),
            Self::Tag(slug) => format!("tag-{slug}-feed"),
        }
    }

    /// Official HTTPS endpoint for this feed.
    pub fn url(&self) -> String {
        match self {
            Self::Main => format!("{RUST_BLOG_BASE_URL}/feed.xml"),
            Self::InsideRust => format!("{RUST_BLOG_BASE_URL}/inside-rust/feed.xml"),
            Self::Tag(slug) => format!("{RUST_BLOG_BASE_URL}/tags/{slug}/feed.xml"),
        }
    }

    /// Builds a validated crawler endpoint. Rights review and explicit user
    /// opt-in remain the responsibility of `SourceRegistry`.
    pub fn endpoint(&self) -> Result<CrawlerEndpoint, crate::EndpointError> {
        CrawlerEndpoint::new(
            self.source_id(),
            self.endpoint_id(),
            self.url(),
            CrawlerSourceKind::Rss,
        )
    }
}

/// Parses one official Rust Blog RSS/Atom response and keeps metadata only.
///
/// `parse_feed` performs the byte, item, depth, UTF-16 and URL safety checks.
/// This wrapper adds the source host invariant and removes unbounded summary
/// content before the result can reach contract projection or the desktop UI.
pub fn parse_rust_blog(
    feed: &RustBlogFeed,
    input: &[u8],
    limits: CrawlLimits,
) -> Result<CrawlBatch, CrawlError> {
    let source_id = feed.source_id();
    let mut batch = parse_feed(&source_id, input, limits)?;
    if !matches!(batch.format, FeedFormat::Rss2 | FeedFormat::Atom) {
        return Err(CrawlError::UnsupportedFormat);
    }
    for (item_index, article) in batch.items.iter_mut().enumerate() {
        let canonical =
            canonical_url(&article.item.url).ok_or(CrawlError::InvalidUrl { item_index })?;
        if !is_rust_blog_url(&canonical) {
            return Err(CrawlError::InvalidUrl { item_index });
        }
        article.item.url = canonical.clone();
        article.canonical_key = canonical;
        article.summary = None;
        article.author = None;
        article.descendants = None;
    }
    Ok(batch)
}

fn is_valid_tag_slug(slug: &str) -> bool {
    let bytes = slug.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 64
        && bytes.first() != Some(&b'-')
        && bytes.last() != Some(&b'-')
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-')
}

fn is_rust_blog_url(url: &str) -> bool {
    let Some(authority) = url
        .strip_prefix("https://")
        .and_then(|value| value.split(['/', '?', '#']).next())
    else {
        return false;
    };
    authority.eq_ignore_ascii_case(RUST_BLOG_HOST)
}

#[cfg(test)]
#[path = "rust_blog_tests.rs"]
mod tests;
