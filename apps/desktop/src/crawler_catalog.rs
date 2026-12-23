//! Read-only metadata for sources that passed the documentation review.
//!
//! These entries describe review state only. They do not approve a source,
//! create a network endpoint, or start a crawler task. A future opt-in flow
//! must still obtain an explicit approval decision before constructing a
//! `CrawlerRuntime`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CrawlerSourceSummary {
    pub(crate) source_id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) endpoint_id: &'static str,
    pub(crate) host: &'static str,
    pub(crate) status: &'static str,
    pub(crate) scope: &'static str,
}

const REVIEWED_SOURCES: [CrawlerSourceSummary; 3] = [
    CrawlerSourceSummary {
        source_id: "hackernews",
        label: "Hacker News",
        endpoint_id: "official-api",
        host: "hacker-news.firebaseio.com",
        status: "Reviewed",
        scope: "metadata-only",
    },
    CrawlerSourceSummary {
        source_id: "github",
        label: "GitHub",
        endpoint_id: "release-or-commit",
        host: "github.com",
        status: "Reviewed",
        scope: "metadata-only",
    },
    CrawlerSourceSummary {
        source_id: "rust-blog",
        label: "Rust Blog",
        endpoint_id: "main-feed",
        host: "blog.rust-lang.org",
        status: "Reviewed",
        scope: "metadata-only",
    },
];

const SYNTHETIC_APPROVED_OPTED_IN_SOURCES: [CrawlerSourceSummary; 1] =
    [CrawlerSourceSummary {
        source_id: "synthetic-github",
        label: "Synthetic GitHub",
        endpoint_id: "release-fixture",
        host: "fixture.example",
        status: "Approved",
        scope: "synthetic-test-fixture",
    }];

pub(crate) fn reviewed_sources() -> &'static [CrawlerSourceSummary] {
    &REVIEWED_SOURCES
}

pub(crate) fn synthetic_approved_opted_in_sources() -> &'static [CrawlerSourceSummary] {
    &SYNTHETIC_APPROVED_OPTED_IN_SOURCES
}

pub(crate) fn status_label(sources: &[CrawlerSourceSummary]) -> String {
    if sources
        .first()
        .is_some()
        && sources
        .iter()
        .all(|source| source.status == "Approved" && source.scope == "synthetic-test-fixture")
    {
        return format!(
            "Synthetic fixture · approved · explicit opt-in · {} source(s)",
            sources.len()
        );
    }
    format!(
        "Reviewed · approval required · {} source(s) · metadata-only",
        sources.len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_exposes_only_reviewed_metadata_sources() {
        let sources = reviewed_sources();
        assert_eq!(sources.len(), 3);
        assert!(sources.iter().all(|source| source.status == "Reviewed"));
        assert!(sources.iter().all(|source| source.scope == "metadata-only"));
        assert!(sources.iter().all(|source| !source.host.is_empty()));
        assert!(status_label(sources).contains("approval required"));
    }

    #[test]
    fn synthetic_catalog_is_explicitly_marked_as_a_fixture() {
        let sources = synthetic_approved_opted_in_sources();
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].status, "Approved");
        assert_eq!(sources[0].scope, "synthetic-test-fixture");
        assert!(status_label(sources).contains("explicit opt-in"));
    }
}
