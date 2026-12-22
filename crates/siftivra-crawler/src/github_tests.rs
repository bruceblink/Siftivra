use super::*;
use crate::github::{
    GITHUB_DEFAULT_PAGE_SIZE, GitHubEndpointKind, GitHubPageRequest, GitHubRepository,
    GitHubRequestError, merge_github_pages,
};

const RELEASE_API: &[u8] = br#"[
  {
    "id": 101,
    "tag_name": "v1.2.3",
    "name": "Siftivra 1.2.3",
    "html_url": "https://github.com/Example/Repo/releases/tag/v1.2.3?utm_source=fixture",
    "published_at": "2026-12-20T10:00:00Z",
    "created_at": "2026-12-19T10:00:00Z",
    "draft": true,
    "prerelease": true,
    "author": {"login": "release-author"},
    "body": "This full body is intentionally ignored.",
    "assets": [{"name": "ignored.tar.gz"}],
    "unknown": {"nested": [1, 2, 3]}
  }
]"#;

const COMMIT_API: &[u8] = br#"[
  {
    "sha": "abc123",
    "html_url": "https://github.com/Example/Repo/commit/abc123#diff",
    "commit": {
      "message": "Fix bounded parser\n\nThe body is not retained.",
      "author": {"name": "Commit Author", "date": "2026-12-20T11:00:00Z"},
      "committer": {"name": "Committer", "date": "2026-12-20T11:01:00Z"}
    },
    "author": {"login": "github-author"},
    "files": [{"filename": "secret.diff"}],
    "stats": {"total": 99},
    "comments_url": "https://api.github.com/comments"
  }
]"#;

const RELEASE_ATOM: &[u8] = br#"<feed xmlns="http://www.w3.org/2005/Atom">
  <title>Releases</title>
  <entry>
    <id>tag:github.com,2008:Repository/Example/Repo/v1.2.3</id>
    <title>v1.2.3</title>
    <link rel="alternate" href="https://github.com/Example/Repo/releases/tag/v1.2.3#fragment"/>
    <published>2026-12-20T10:00:00Z</published>
    <updated>2026-12-20T10:05:00Z</updated>
    <author><name>release-author</name></author>
    <content>Release body is not retained.</content>
  </entry>
</feed>"#;

const COMMIT_ATOM: &[u8] = br#"<feed xmlns="http://www.w3.org/2005/Atom">
  <entry>
    <id>tag:github.com,2008:Commit/abc123</id>
    <title>Fix Atom parser\nignored body</title>
    <link href="https://github.com/Example/Repo/commit/abc123"/>
    <updated>2026-12-20T11:00:00Z</updated>
    <author><name>commit-author</name></author>
  </entry>
</feed>"#;

#[test]
fn parses_release_api_metadata_and_flags() {
    let batch = parse_github_release_api("github-release", RELEASE_API, CrawlLimits::default())
        .expect("release API fixture parses");
    assert_eq!(batch.format, FeedFormat::GitHubReleaseApi);
    assert_eq!(batch.parser_version, GITHUB_RELEASE_API_PARSER_VERSION);
    assert_eq!(batch.items.len(), 1);
    assert_eq!(batch.items[0].id(), "101");
    assert_eq!(batch.items[0].item.title, "Siftivra 1.2.3");
    assert_eq!(
        batch.items[0].item.url,
        "https://github.com/Example/Repo/releases/tag/v1.2.3"
    );
    assert_eq!(batch.items[0].author.as_deref(), Some("release-author"));
    assert_eq!(
        batch.items[0].item.extra,
        Some(serde_json::json!({"draft": true, "prerelease": true}))
    );
    assert_eq!(batch.items[0].summary, None);
}

#[test]
fn parses_commit_api_title_only_and_ignores_diff_fields() {
    let batch = parse_github_commit_api("github-commit", COMMIT_API, CrawlLimits::default())
        .expect("commit API fixture parses");
    assert_eq!(batch.format, FeedFormat::GitHubCommitApi);
    assert_eq!(batch.parser_version, GITHUB_COMMIT_API_PARSER_VERSION);
    assert_eq!(batch.items[0].id(), "abc123");
    assert_eq!(batch.items[0].item.title, "Fix bounded parser");
    assert_eq!(batch.items[0].author.as_deref(), Some("github-author"));
    assert_eq!(
        batch.items[0].item.pub_date,
        Some(serde_json::json!("2026-12-20T11:00:00Z"))
    );
    assert_eq!(batch.items[0].summary, None);
    assert_eq!(batch.items[0].descendants, None);
}

#[test]
fn parses_release_and_commit_atom_with_separate_identities() {
    let release = parse_github_release_atom("github-release", RELEASE_ATOM, CrawlLimits::default())
        .expect("release Atom fixture parses");
    assert_eq!(release.format, FeedFormat::GitHubReleaseAtom);
    assert_eq!(release.parser_version, GITHUB_RELEASE_ATOM_PARSER_VERSION);
    assert_eq!(release.items[0].author.as_deref(), Some("release-author"));
    assert_eq!(release.items[0].item.title, "v1.2.3");
    assert_eq!(
        release.items[0].item.extra,
        Some(serde_json::json!({"draft": false, "prerelease": false}))
    );

    let commit = parse_github_commit_atom("github-commit", COMMIT_ATOM, CrawlLimits::default())
        .expect("commit Atom fixture parses");
    assert_eq!(commit.format, FeedFormat::GitHubCommitAtom);
    assert_eq!(commit.parser_version, GITHUB_COMMIT_ATOM_PARSER_VERSION);
    assert_eq!(commit.items[0].item.title, "Fix Atom parser\\nignored body");
    assert_eq!(commit.items[0].author.as_deref(), Some("commit-author"));
}

#[test]
fn preserves_order_and_diagnoses_canonical_duplicates() {
    let input = br#"[
      {"id": 1, "tag_name": "first", "html_url": "https://github.com/o/r/releases/tag/v1#one", "published_at": "2026-12-20T00:00:00Z"},
      {"id": 2, "tag_name": "second", "html_url": "https://github.com/o/r/releases/tag/v2", "published_at": "2026-12-19T00:00:00Z"},
      {"id": 3, "tag_name": "duplicate", "html_url": "https://github.com/o/r/releases/tag/v1", "published_at": "2026-12-18T00:00:00Z"}
    ]"#;
    let batch = parse_github_release_api("github-release", input, CrawlLimits::default())
        .expect("duplicate fixture parses");
    assert_eq!(
        batch
            .items
            .iter()
            .map(CrawledArticle::id)
            .collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert!(matches!(
        batch.diagnostics.as_slice(),
        [CrawlDiagnostic::Duplicate { item_index: 2, .. }]
    ));
}

#[test]
fn legal_empty_responses_are_empty_batches() {
    let json = parse_github_commit_api("github-commit", b"[]", CrawlLimits::default())
        .expect("empty JSON is valid");
    assert_eq!(json.status, CrawlStatus::Empty);
    assert_eq!(json.health, CrawlHealth::Empty);
    assert!(json.items.is_empty());

    let atom = parse_github_release_atom(
        "github-release",
        br#"<feed xmlns="http://www.w3.org/2005/Atom"><title>empty</title></feed>"#,
        CrawlLimits::default(),
    )
    .expect("empty Atom is valid");
    assert_eq!(atom.status, CrawlStatus::Empty);
    assert_eq!(atom.health, CrawlHealth::Empty);
}

#[test]
fn missing_fields_and_malformed_payloads_fail_closed() {
    let missing = br#"[{"id": 1, "tag_name": "v1", "published_at": "2026-12-20T00:00:00Z"}]"#;
    assert_eq!(
        parse_github_release_api("github-release", missing, CrawlLimits::default()),
        Err(CrawlError::MissingField {
            item_index: 0,
            field: "url"
        })
    );
    assert!(matches!(
        parse_github_commit_api("github-commit", b"[{bad", CrawlLimits::default()),
        Err(CrawlError::MalformedJson(_))
    ));
    assert!(matches!(
        parse_github_release_atom("github-release", b"<feed><entry>", CrawlLimits::default()),
        Err(CrawlError::MalformedXml(_))
    ));
}

#[test]
fn rejects_private_hosts_http_urls_and_bounds() {
    let private = br#"[{"id": 1, "tag_name": "v1", "html_url": "https://github.example.invalid/releases/v1", "published_at": "2026-12-20T00:00:00Z"}]"#;
    assert_eq!(
        parse_github_release_api("github-release", private, CrawlLimits::default()),
        Err(CrawlError::InvalidUrl { item_index: 0 })
    );
    let http = br#"[{"id": 1, "tag_name": "v1", "html_url": "http://github.com/o/r/releases/v1", "published_at": "2026-12-20T00:00:00Z"}]"#;
    assert_eq!(
        parse_github_release_api("github-release", http, CrawlLimits::default()),
        Err(CrawlError::InvalidUrl { item_index: 0 })
    );
    let too_many = br#"[{"id": 1, "tag_name": "v1", "html_url": "https://github.com/o/r/releases/v1", "published_at": "2026-12-20T00:00:00Z"},{"id": 2, "tag_name": "v2", "html_url": "https://github.com/o/r/releases/v2", "published_at": "2026-12-20T00:00:00Z"}]"#;
    assert_eq!(
        parse_github_release_api(
            "github-release",
            too_many,
            CrawlLimits {
                max_items: 1,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::ItemLimitExceeded { max: 1 })
    );
    assert!(matches!(
        parse_github_release_api(
            "github-release",
            RELEASE_API,
            CrawlLimits {
                max_bytes: RELEASE_API.len() - 1,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::InputTooLarge { .. })
    ));
}

#[test]
fn text_and_depth_bounds_apply_to_retained_metadata() {
    let long_title = serde_json::json!([{
        "id": 1,
        "tag_name": "v1",
        "name": "x".repeat(12),
        "html_url": "https://github.com/o/r/releases/v1",
        "published_at": "2026-12-20T00:00:00Z",
        "unknown": {"nested": true}
    }]);
    let input = serde_json::to_vec(&long_title).expect("fixture serializes");
    assert!(matches!(
        parse_github_release_api(
            "github-release",
            &input,
            CrawlLimits {
                max_text_utf16: 2,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::FieldTooLong { .. })
    ));
    assert_eq!(
        parse_github_release_api(
            "github-release",
            RELEASE_API,
            CrawlLimits {
                max_depth: 1,
                ..CrawlLimits::default()
            }
        ),
        Err(CrawlError::DepthLimitExceeded { max: 1 })
    );
}

#[test]
fn draft_release_can_have_unknown_publication_time_without_fabrication() {
    let input = br#"[{"id": 1, "tag_name": "draft", "html_url": "https://github.com/o/r/releases/draft", "draft": true, "published_at": null, "created_at": "2026-12-20T00:00:00Z"}]"#;
    let batch = parse_github_release_api("github-release", input, CrawlLimits::default())
        .expect("draft release fixture parses");
    assert_eq!(batch.items[0].item.pub_date, None);
}

#[test]
fn published_release_requires_published_at_even_when_created_at_exists() {
    let input = br#"[{"id": 1, "tag_name": "published", "html_url": "https://github.com/o/r/releases/published", "created_at": "2026-12-20T00:00:00Z"}]"#;
    assert_eq!(
        parse_github_release_api("github-release", input, CrawlLimits::default()),
        Err(CrawlError::MissingField {
            item_index: 0,
            field: "published_at"
        })
    );
}

#[test]
fn github_request_descriptor_keeps_endpoint_identity_and_bounds_path_parts() {
    let repository = GitHubRepository::new("Example", "Repo").expect("repository is valid");
    let first = GitHubPageRequest::first(
        repository.clone(),
        GitHubEndpointKind::ReleaseApi,
        GITHUB_DEFAULT_PAGE_SIZE,
    )
    .expect("first release request is valid");
    assert_eq!(first.kind(), GitHubEndpointKind::ReleaseApi);
    assert_eq!(first.page(), Some(1));
    assert_eq!(first.page_size(), Some(GITHUB_DEFAULT_PAGE_SIZE));
    assert_eq!(
        first.url(),
        "https://api.github.com/Example/Repo/releases?page=1&per_page=30"
    );

    let second = first.next_page().expect("second page is valid");
    assert_eq!(second.page(), Some(2));
    assert_eq!(
        second.url(),
        "https://api.github.com/Example/Repo/releases?page=2&per_page=30"
    );

    let atom = GitHubPageRequest::first(
        repository,
        GitHubEndpointKind::CommitAtom,
        GITHUB_DEFAULT_PAGE_SIZE,
    )
    .expect("Atom request is valid");
    assert_eq!(atom.url(), "https://github.com/Example/Repo/commits.atom");
    assert_eq!(
        atom.next_page(),
        Err(GitHubRequestError::AtomDoesNotSupportPagination)
    );
    assert_eq!(
        GitHubRepository::new("Example/evil", "Repo"),
        Err(GitHubRequestError::InvalidRepositoryPart { field: "owner" })
    );
    assert_eq!(
        GitHubPageRequest::first(
            GitHubRepository::new("Example", "Repo").expect("repository is valid"),
            GitHubEndpointKind::CommitApi,
            0,
        ),
        Err(GitHubRequestError::PageSizeOutOfRange { page_size: 0 })
    );
}

#[test]
fn merge_github_pages_preserves_order_and_deduplicates_across_pages() {
    let first = parse_github_release_api("github-release", RELEASE_API, CrawlLimits::default())
        .expect("first page parses");
    let second_input = br#"[
      {"id": 202, "tag_name": "second", "html_url": "https://github.com/Example/Repo/releases/tag/v2", "published_at": "2026-12-19T10:00:00Z"},
      {"id": 303, "tag_name": "duplicate", "html_url": "https://github.com/Example/Repo/releases/tag/v1.2.3", "published_at": "2026-12-18T10:00:00Z"}
    ]"#;
    let second = parse_github_release_api("github-release", second_input, CrawlLimits::default())
        .expect("second page parses");
    let merged = merge_github_pages(
        "github-release",
        GitHubFeedKind::ReleaseApi,
        &[first, second],
        CrawlLimits::default(),
    )
    .expect("pages merge");

    assert_eq!(
        merged
            .items
            .iter()
            .map(CrawledArticle::id)
            .collect::<Vec<_>>(),
        ["101", "202"]
    );
    assert!(merged.diagnostics.iter().any(|diagnostic| matches!(
        diagnostic,
        CrawlDiagnostic::Duplicate {
            item_index: 2,
            canonical_key
        } if canonical_key.ends_with("/v1.2.3")
    )));
}

#[test]
fn merge_github_pages_rejects_cross_source_or_cross_endpoint_batches() {
    let release = parse_github_release_api("github-release", RELEASE_API, CrawlLimits::default())
        .expect("release page parses");
    let commit = parse_github_commit_api("github-commit", COMMIT_API, CrawlLimits::default())
        .expect("commit page parses");
    assert_eq!(
        merge_github_pages(
            "github-release",
            GitHubFeedKind::ReleaseApi,
            &[release.clone(), commit],
            CrawlLimits::default(),
        ),
        Err(GitHubRequestError::SourceMismatch)
    );
    assert_eq!(
        merge_github_pages(
            "github-release",
            GitHubFeedKind::CommitApi,
            &[release],
            CrawlLimits::default(),
        ),
        Err(GitHubRequestError::EndpointKindMismatch)
    );
}
