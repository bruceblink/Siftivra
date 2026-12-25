use std::{collections::BTreeMap, fmt};

use siftivra_core::vnext::{ArticleIdentity, CanonicalArticleUrl};

/// The wire ID is a remote reference, never a local reading identity. Preserve
/// the distinction between numeric and string IDs, including identical spelling.
#[derive(Clone, Eq, Ord, PartialEq, PartialOrd)]
pub enum RemoteId {
    Text(String),
    Number(String),
}

impl fmt::Debug for RemoteId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RemoteId(<redacted>)")
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SourceQuality {
    Success,
    Cache,
    DegradedCache,
    StaleCache,
    Empty,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceReport {
    pub source_id: String,
    pub quality: SourceQuality,
    /// Unknown or unparseable wire timestamps are not replaced with wall time.
    pub updated_at_ms: Option<u64>,
    pub item_count: usize,
}

/// An observation has source provenance even when several observations share
/// one ArticleIdentity. The original URL is retained but never Debug-printed.
#[derive(Clone, Eq, PartialEq)]
pub struct ArticleObservation {
    pub source_id: String,
    pub remote_id: RemoteId,
    pub original_url: String,
    pub title: String,
    pub published_at_ms: Option<u64>,
    pub source_quality: SourceQuality,
    pub source_updated_at_ms: Option<u64>,
    pub observed_at_ms: Option<u64>,
    pub(crate) canonical_url: CanonicalArticleUrl,
}

impl ArticleObservation {
    pub fn canonical_url(&self) -> &CanonicalArticleUrl {
        &self.canonical_url
    }
}

impl fmt::Debug for ArticleObservation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ArticleObservation")
            .field("identity", &self.canonical_url.identity())
            .field("published_at_ms", &self.published_at_ms)
            .field("source_quality", &self.source_quality)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Article {
    pub identity: ArticleIdentity,
    canonical_url: CanonicalArticleUrl,
    observations: Vec<ArticleObservation>,
}

impl Article {
    pub fn canonical_url(&self) -> &CanonicalArticleUrl {
        &self.canonical_url
    }

    /// Stable representative: latest known date, then source and wire ID, then
    /// raw URL and title. All other observations remain available.
    pub fn representative(&self) -> &ArticleObservation {
        &self.observations[0]
    }

    pub fn observations(&self) -> &[ArticleObservation] {
        &self.observations
    }
}

const MAX_OBSERVATIONS: usize = 3_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AggregateError {
    Capacity,
    Collision,
}

pub(crate) fn aggregate(
    observations: Vec<ArticleObservation>,
) -> Result<Vec<Article>, AggregateError> {
    aggregate_with(observations, CanonicalArticleUrl::identity)
}

fn aggregate_with(
    observations: Vec<ArticleObservation>,
    identity: impl Fn(&CanonicalArticleUrl) -> ArticleIdentity,
) -> Result<Vec<Article>, AggregateError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(AggregateError::Capacity);
    }
    let mut grouped: BTreeMap<ArticleIdentity, Article> = BTreeMap::new();
    for observation in observations {
        let key = identity(&observation.canonical_url);
        let article = grouped.entry(key).or_insert_with(|| Article {
            identity: key,
            canonical_url: observation.canonical_url.clone(),
            observations: Vec::new(),
        });
        if article.canonical_url != observation.canonical_url {
            return Err(AggregateError::Collision);
        }
        article.observations.push(observation);
    }
    let mut articles: Vec<_> = grouped.into_values().collect();
    for article in &mut articles {
        article.observations.sort_by(|a, b| {
            b.published_at_ms
                .cmp(&a.published_at_ms)
                .then_with(|| a.source_id.cmp(&b.source_id))
                .then_with(|| a.remote_id.cmp(&b.remote_id))
                .then_with(|| a.original_url.cmp(&b.original_url))
                .then_with(|| a.title.cmp(&b.title))
                .then_with(|| a.source_quality.cmp(&b.source_quality))
                .then_with(|| a.source_updated_at_ms.cmp(&b.source_updated_at_ms))
                .then_with(|| a.observed_at_ms.cmp(&b.observed_at_ms))
        });
    }
    articles.sort_by(|a, b| {
        b.representative()
            .published_at_ms
            .cmp(&a.representative().published_at_ms)
            .then_with(|| a.identity.cmp(&b.identity))
    });
    Ok(articles)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observation(url: &str) -> ArticleObservation {
        ArticleObservation {
            source_id: "synthetic".into(),
            remote_id: RemoteId::Text("id".into()),
            original_url: url.into(),
            canonical_url: CanonicalArticleUrl::parse(url).unwrap(),
            title: "synthetic".into(),
            published_at_ms: None,
            source_quality: SourceQuality::Success,
            source_updated_at_ms: None,
            observed_at_ms: None,
        }
    }

    #[test]
    fn forced_digest_collision_of_distinct_urls_is_rejected() {
        let one = observation("https://example.test/one");
        let two = observation("https://example.test/two");
        let identity = one.canonical_url.identity();
        assert_eq!(
            aggregate_with(vec![one, two], |_| identity),
            Err(AggregateError::Collision)
        );
    }

    #[test]
    fn aggregator_capacity_is_bounded_even_without_wire_adapter() {
        let row = observation("https://example.test/one");
        assert_eq!(
            aggregate(vec![row; MAX_OBSERVATIONS + 1]),
            Err(AggregateError::Capacity)
        );
    }
}
