use super::*;
use crate::{HACKERNEWS_PARSER_VERSION, HACKERNEWS_STORY_IDS_PARSER_VERSION};

fn catalog() -> Vec<ReviewedEndpointDefinition> {
    reviewed_source_catalog(
        GitHubRepository::new("Example", "Repo").expect("repository is valid"),
        42,
        [
            RustBlogFeed::Main,
            RustBlogFeed::InsideRust,
            RustBlogFeed::tag("async").expect("tag is valid"),
        ],
    )
    .expect("reviewed catalog should build")
}

#[test]
fn catalog_has_stable_order_and_unique_source_endpoint_identity() {
    let definitions = catalog();
    assert_eq!(definitions.len(), 9);
    assert_eq!(
        definitions[0].kind(),
        ReviewedEndpointKind::HackerNewsTopStories
    );
    assert_eq!(definitions[1].kind(), ReviewedEndpointKind::HackerNewsItem);
    assert_eq!(
        definitions[2].kind(),
        ReviewedEndpointKind::GitHubReleaseApi
    );
    assert_eq!(definitions[3].kind(), ReviewedEndpointKind::GitHubCommitApi);
    assert_eq!(
        definitions[4].kind(),
        ReviewedEndpointKind::GitHubReleaseAtom
    );
    assert_eq!(
        definitions[5].kind(),
        ReviewedEndpointKind::GitHubCommitAtom
    );
    assert_eq!(definitions[6].kind(), ReviewedEndpointKind::RustBlogMain);
    assert_eq!(
        definitions[7].kind(),
        ReviewedEndpointKind::RustBlogInsideRust
    );
    assert_eq!(definitions[8].kind(), ReviewedEndpointKind::RustBlogTag);

    let mut identities = definitions
        .iter()
        .map(|definition| {
            (
                definition.source_id().to_owned(),
                definition.endpoint_id().to_owned(),
            )
        })
        .collect::<Vec<_>>();
    let original_len = identities.len();
    identities.sort();
    identities.dedup();
    assert_eq!(identities.len(), original_len);
}

#[test]
fn catalog_metadata_matches_generated_urls_and_parser_identity() {
    let definitions = catalog();
    for definition in &definitions {
        assert_eq!(definition.rights_status(), SourceRightsStatus::Reviewed);
        assert!(definition.metadata_only());
        assert!(definition.approval_required());
        assert!(!definition.schedulable());
        assert!(definition.url().starts_with("https://"));
        let host = definition
            .url()
            .strip_prefix("https://")
            .and_then(|value| value.split('/').next())
            .expect("catalog URL has a host");
        assert_eq!(definition.host(), host);
        assert!(!definition.parser_version().is_empty());
    }

    let hn_top = &definitions[0];
    assert_eq!(hn_top.source_id(), "hackernews");
    assert_eq!(hn_top.endpoint_id(), "topstories");
    assert_eq!(hn_top.host(), "hacker-news.firebaseio.com");
    assert!(hn_top.url().ends_with("/topstories.json"));
    assert_eq!(hn_top.parser_version(), HACKERNEWS_STORY_IDS_PARSER_VERSION);

    let hn_item = &definitions[1];
    assert_eq!(hn_item.endpoint_id(), "item");
    assert!(hn_item.url().ends_with("/item/42.json"));
    assert_eq!(hn_item.parser_version(), HACKERNEWS_PARSER_VERSION);

    let github_release = &definitions[2];
    let github_commit = &definitions[3];
    assert_eq!(github_release.source_id(), "github/Example/Repo");
    assert_eq!(github_release.host(), "api.github.com");
    assert!(
        github_release
            .url()
            .contains("/releases?page=1&per_page=30")
    );
    assert!(github_commit.url().contains("/commits?page=1&per_page=30"));
    assert_ne!(
        github_release.parser_version(),
        github_commit.parser_version()
    );

    let rust_main = &definitions[6];
    let rust_inside = &definitions[7];
    let rust_tag = &definitions[8];
    assert_eq!(rust_main.url(), "https://blog.rust-lang.org/feed.xml");
    assert_eq!(
        rust_inside.url(),
        "https://blog.rust-lang.org/inside-rust/feed.xml"
    );
    assert_eq!(
        rust_tag.url(),
        "https://blog.rust-lang.org/tags/async/feed.xml"
    );
    assert_eq!(rust_main.parser_version(), PARSER_VERSION);
}

#[test]
fn catalog_never_converts_reviewed_metadata_into_a_schedulable_registry_endpoint() {
    let definitions = catalog();
    assert!(catalog_is_reviewed_only(&definitions));
    assert!(definitions.iter().all(|definition| {
        definition.rights_status() != SourceRightsStatus::Approved
            && !definition.schedulable()
            && definition.approval_required()
    }));
}

#[test]
fn catalog_rejects_zero_hackernews_item_id() {
    assert_eq!(
        reviewed_source_catalog(
            GitHubRepository::new("Example", "Repo").expect("repository is valid"),
            0,
            [RustBlogFeed::Main],
        ),
        Err(SourceCatalogError::HackerNews(CrawlError::InvalidItem {
            item_index: 0,
            message: "Hacker News item ID must be a positive integer".to_owned(),
        }))
    );
}
