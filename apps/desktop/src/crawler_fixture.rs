//! Local crawler-to-UI fixture integration.
//!
//! The desktop default scene uses these bounded synthetic responses to exercise
//! the same parser, contract projection, contract validation and core reducer
//! boundaries that a reviewed source will use later. No socket, credential or
//! LatestNews data directory is involved.

use siftivra_core::feed::{ApplyOutcome, FeedItem, Reducer, Scope, SourceResult};
use siftivra_crawler::{CrawlBatch, CrawlLimits, RustBlogFeed, parse_hackernews, parse_rust_blog};

use crate::crawler_projection::project_batches_to_feed;

const OBSERVED_AT_MILLIS: u64 = 1_797_735_600_000;

const RSS_FIXTURE: &[u8] = br#"
<rss version="2.0">
  <channel>
    <title>Rust Blog fixture</title>
    <item>
      <guid>fixture-filter-composition</guid>
      <title>Traits make filters composable</title>
      <link>https://blog.rust-lang.org/2026/12/20/filter-composition.html</link>
      <pubDate>2026-12-20T02:20:00Z</pubDate>
    </item>
    <item>
      <guid>fixture-gui-reading</guid>
      <title>A small GUI for offline reading</title>
      <link>https://blog.rust-lang.org/2026/12/20/gui-reading.html</link>
      <pubDate>2026-12-20T02:10:00Z</pubDate>
    </item>
  </channel>
</rss>
"#;

const HACKERNEWS_FIXTURE: &[u8] = br#"
[
  {
    "id": 1,
    "type": "story",
    "title": "How Rust makes offline apps reliable",
    "url": "https://example.test/articles/rust-offline",
    "time": 1797734700
  },
  {
    "id": 2,
    "type": "story",
    "title": "Cargo lockfiles keep fixture tests deterministic",
    "url": "https://example.test/articles/cargo-lock",
    "time": 1797733800
  }
]
"#;

/// Loads the default desktop feed through the crawler and contract boundaries.
pub(crate) fn load_crawler_fixture_items() -> Result<Vec<FeedItem>, String> {
    load_crawler_items_from_inputs(RSS_FIXTURE, HACKERNEWS_FIXTURE)
}

/// Builds a bounded, offline fixture for UI text shaping and wrapping checks.
/// The item enters the same core reducer boundary as the normal crawler fixture;
/// it never represents a reviewed or network-backed source.
pub(crate) fn load_mixed_language_fixture_items() -> Result<Vec<FeedItem>, String> {
    let title = format!("系统设计：Rust の未来 🚀 — {}", "A".repeat(180));
    let source = format!("source-{}-研究", "x".repeat(64));
    let url = format!("https://example.test/articles/{}", "segment/".repeat(24));
    let item = FeedItem::with_sources(
        "fixture-mixed-language",
        title,
        url,
        "2026-12-23T10:00:00+08:00",
        ["engineering", "研究", source.as_str()],
    );
    let scope = Scope::from("offline-mixed-language-fixture");
    let mut reducer = Reducer::default();
    if reducer.apply(scope.clone(), SourceResult::complete(vec![item])) != ApplyOutcome::Applied {
        return Err("mixed-language fixture reducer rejected the item".to_owned());
    }
    reducer
        .snapshot(scope)
        .map(|snapshot| snapshot.items().to_vec())
        .ok_or_else(|| "mixed-language fixture reducer produced no snapshot".to_owned())
}

fn load_crawler_items_from_inputs(rss: &[u8], hackernews: &[u8]) -> Result<Vec<FeedItem>, String> {
    let batches = parse_batches(rss, hackernews)?;
    project_batches_to_feed(
        &batches,
        OBSERVED_AT_MILLIS,
        "offline-crawler-fixture",
        "crawler fixture",
    )
}

fn parse_batches(rss: &[u8], hackernews: &[u8]) -> Result<Vec<CrawlBatch>, String> {
    let limits = CrawlLimits::default();
    let rss = parse_rust_blog(&RustBlogFeed::Main, rss, limits)
        .map_err(|error| format!("RSS crawler parse failed: {error}"))?;
    let hackernews = parse_hackernews("hackernews", hackernews, limits)
        .map_err(|error| format!("Hacker News crawler parse failed: {error}"))?;
    Ok(vec![rss, hackernews])
}

#[cfg(test)]
mod tests {
    use siftivra_core::feed::FeedItem;
    use siftivra_crawler::{
        CrawlHealth, CrawlStatus, CrawlerHttpResponse, CrawlerSourceKind, ResponseValidators,
        SourceEndpointPolicy, SourcePolicy, SourceRegistry, SourceRightsStatus,
        parse_github_release_api, project_source_responses,
    };
    use siftivra_crawler_transport::{
        CrawlerGet, CrawlerRequestId, CrawlerRuntime, TransportError,
    };
    use std::sync::{Arc, Mutex, PoisonError};

    use super::*;
    use crate::crawler_outcome::outcome_to_feed_result;
    use crate::feed::{FeedStatus, apply_fixture_result};
    use crate::remote_feed_result::RemoteFeedResult;

    const GITHUB_RELEASE_FIXTURE: &[u8] = br#"
[
  {
    "id": 101,
    "tag_name": "v1.2.3",
    "name": "Siftivra 1.2.3",
    "html_url": "https://github.com/Example/Repo/releases/tag/v1.2.3",
    "published_at": "2026-12-20T03:00:00Z",
    "draft": false,
    "prerelease": false,
    "body": "This body is intentionally ignored."
  }
]
"#;

    fn previous_item() -> FeedItem {
        FeedItem::new(
            "previous",
            "Previous feed item",
            "https://example.test/previous",
            "2026-12-20T00:00:00Z",
            "fixture",
        )
    }

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct GetCall {
        request_id: Option<CrawlerRequestId>,
        url: String,
        validators: ResponseValidators,
    }

    #[derive(Debug)]
    struct FixtureGet {
        calls: Mutex<Vec<GetCall>>,
        response: CrawlerHttpResponse,
    }

    impl FixtureGet {
        fn calls(&self) -> Vec<GetCall> {
            self.calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }
    }

    impl CrawlerGet for FixtureGet {
        fn get(
            &self,
            request_id: Option<CrawlerRequestId>,
            endpoint: &siftivra_crawler::CrawlerEndpoint,
            validators: &ResponseValidators,
        ) -> Result<CrawlerHttpResponse, TransportError> {
            self.calls
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(GetCall {
                    request_id,
                    url: endpoint.url.clone(),
                    validators: validators.clone(),
                });
            Ok(self.response.clone())
        }

        fn cancel(&self, _request_id: CrawlerRequestId) {}

        fn fence(&self, _request_id: CrawlerRequestId) {}
    }

    #[test]
    fn crawler_fixture_projects_four_rows_into_the_feed() {
        let items = load_crawler_fixture_items().expect("crawler fixture should load");

        assert_eq!(items.len(), 4);
        assert_eq!(items[0].id, "1");
        assert!(items[0].source_ids.contains("hackernews"));
        assert!(items.iter().any(|item| {
            item.id == "fixture-filter-composition" && item.source_ids.contains("rust-blog")
        }));
    }

    #[test]
    fn mixed_language_fixture_keeps_unicode_and_bounded_long_text() {
        let items = load_mixed_language_fixture_items().expect("mixed fixture should reduce");
        assert_eq!(items.len(), 1);
        assert!(items[0].title.contains("系统设计"));
        assert!(items[0].title.contains('🚀'));
        assert!(items[0].source_ids.contains("研究"));
        assert!(items[0].title.len() < 500);
        assert!(items[0].url.starts_with("https://example.test/"));
    }

    #[test]
    fn github_source_adapter_projects_metadata_into_the_feed_boundary() {
        let batch = parse_github_release_api(
            "github-release",
            GITHUB_RELEASE_FIXTURE,
            CrawlLimits::default(),
        )
        .expect("GitHub release fixture should parse");
        let items = project_batches_to_feed(
            &[batch],
            OBSERVED_AT_MILLIS,
            "offline-crawler-fixture",
            "crawler fixture",
        )
        .expect("GitHub batch should enter the feed boundary");

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "101");
        assert_eq!(items[0].title, "Siftivra 1.2.3");
        assert_eq!(items[0].source_ids.len(), 1);
        assert!(items[0].source_ids.contains("github-release"));
        assert_eq!(items[0].published_at, "2026-12-20T03:00:00Z");
    }

    #[test]
    fn crawler_runtime_outcome_projects_github_release_into_feed() {
        const NOW: u64 = 1_797_735_600_000;
        const ENDPOINT_URL: &str = "https://api.github.com/Example/Repo/releases";

        let mut policy = SourcePolicy::new("github", "GitHub");
        policy
            .add_endpoint(SourceEndpointPolicy::new(
                "github",
                "release-api",
                ENDPOINT_URL,
                CrawlerSourceKind::GitHubReleaseApi,
            ))
            .expect("GitHub endpoint policy should be valid");
        let mut registry = SourceRegistry::default();
        registry
            .register(policy)
            .expect("GitHub source policy should register");
        registry
            .transition_status("github", SourceRightsStatus::Reviewed)
            .expect("review status should be accepted");
        registry
            .transition_status("github", SourceRightsStatus::Approved)
            .expect("approval status should be accepted in this synthetic fixture");
        registry
            .opt_in("github", "release-api", NOW)
            .expect("synthetic fixture endpoint should be explicitly opted in");

        let mut runtime = CrawlerRuntime::from_registry(registry, "github", "release-api", NOW)
            .expect("approved synthetic endpoint should create a runtime");
        let lease = runtime
            .start("github", "release-api", NOW)
            .expect("runtime should start one synthetic lease");
        let response = CrawlerHttpResponse::status(200, ENDPOINT_URL, GITHUB_RELEASE_FIXTURE);
        let outcome = runtime
            .finish(lease, &response, NOW, Some("page-1"))
            .expect("runtime should parse the synthetic GitHub response");
        let RemoteFeedResult::Complete(items) =
            outcome_to_feed_result(&outcome, &[], OBSERVED_AT_MILLIS)
                .expect("runtime outcome should cross the desktop feed boundary")
        else {
            panic!("successful runtime outcome should produce a complete feed");
        };

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "101");
        assert_eq!(items[0].title, "Siftivra 1.2.3");
        assert!(items[0].source_ids.contains("github"));
        assert_eq!(items[0].published_at, "2026-12-20T03:00:00Z");
        assert_eq!(
            runtime
                .state("github", "release-api")
                .and_then(|state| state.cursor.as_deref()),
            Some("page-1")
        );
    }

    #[test]
    fn crawler_runtime_mock_get_projects_rss_into_feed() {
        const NOW: u64 = 1_797_735_600_000;
        const ENDPOINT_URL: &str = "https://fixture.example/rust-blog.xml";

        let mut policy = SourcePolicy::new("synthetic-rust-blog", "Synthetic Rust Blog");
        policy
            .add_endpoint(SourceEndpointPolicy::new(
                "synthetic-rust-blog",
                "rss",
                ENDPOINT_URL,
                CrawlerSourceKind::Rss,
            ))
            .expect("synthetic RSS endpoint policy should be valid");
        let mut registry = SourceRegistry::default();
        registry
            .register(policy)
            .expect("synthetic source policy should register");
        registry
            .transition_status("synthetic-rust-blog", SourceRightsStatus::Reviewed)
            .expect("synthetic review status should be accepted");
        registry
            .transition_status("synthetic-rust-blog", SourceRightsStatus::Approved)
            .expect("synthetic approval status should be accepted");
        registry
            .opt_in("synthetic-rust-blog", "rss", NOW)
            .expect("synthetic endpoint should be explicitly opted in");

        let getter = Arc::new(FixtureGet {
            calls: Mutex::new(Vec::new()),
            response: CrawlerHttpResponse::ok(ENDPOINT_URL, RSS_FIXTURE),
        });
        let getter_port: Arc<dyn CrawlerGet> = getter.clone();
        let mut runtime = CrawlerRuntime::from_registry_with_getter(
            registry,
            "synthetic-rust-blog",
            "rss",
            NOW,
            getter_port,
        )
        .expect("approved synthetic endpoint should create a runtime");
        let outcome = runtime
            .run_once(
                "synthetic-rust-blog",
                "rss",
                NOW,
                Some(71),
                Some("feed-revision-1"),
            )
            .expect("runtime should execute the synthetic RSS GET");
        let RemoteFeedResult::Complete(items) =
            outcome_to_feed_result(&outcome, &[], OBSERVED_AT_MILLIS)
                .expect("runtime outcome should cross the desktop feed boundary")
        else {
            panic!("successful runtime outcome should produce a complete feed");
        };

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "fixture-filter-composition");
        assert_eq!(items[0].title, "Traits make filters composable");
        assert!(items[0].source_ids.contains("synthetic-rust-blog"));
        assert_eq!(items[0].published_at, "2026-12-20T02:20:00Z");
        assert_eq!(
            runtime
                .state("synthetic-rust-blog", "rss")
                .and_then(|state| state.cursor.as_deref()),
            Some("feed-revision-1")
        );
        assert_eq!(
            getter.calls(),
            vec![GetCall {
                request_id: Some(71),
                url: ENDPOINT_URL.to_owned(),
                validators: ResponseValidators::default(),
            }]
        );
    }

    #[test]
    fn legacy_latestnews_fixture_remains_a_valid_test_constant() {
        serde_json::from_slice::<serde_json::Value>(crate::feed::FIXTURE_BATCH_JSON)
            .expect("legacy fixture JSON should remain available for remote tests");
    }

    #[test]
    fn empty_or_undated_rows_do_not_receive_observation_time() {
        let input = br#"<rss><channel><item><guid>undated</guid><title>Undated</title><link>https://blog.rust-lang.org/undated</link></item></channel></rss>"#;
        let batch = parse_rust_blog(&RustBlogFeed::Main, input, CrawlLimits::default())
            .expect("undated RSS row should parse");
        assert_eq!(batch.status, CrawlStatus::Complete);
        assert_eq!(batch.health, CrawlHealth::Healthy);
        assert_eq!(batch.items[0].item.pub_date, None);

        let sources = project_source_responses(
            &[
                batch,
                parse_hackernews("hackernews", b"null", CrawlLimits::default())
                    .expect("null Hacker News response is empty"),
            ],
            OBSERVED_AT_MILLIS,
        )
        .expect("undated source should project");
        sources[0]
            .validate()
            .expect("undated projected source should validate");
        assert_eq!(sources[0].items[0].pub_date, None);
    }

    #[test]
    fn malformed_rss_and_json_keep_the_previous_feed() {
        for (rss, hackernews, expected) in [
            (
                b"<rss><channel>".as_slice(),
                HACKERNEWS_FIXTURE,
                "RSS crawler parse failed",
            ),
            (
                RSS_FIXTURE,
                b"{bad json}".as_slice(),
                "Hacker News crawler parse failed",
            ),
        ] {
            let error = load_crawler_items_from_inputs(rss, hackernews)
                .expect_err("malformed crawler fixture must fail");
            assert!(error.contains(expected));
            let previous = vec![previous_item()];
            let (items, status) = apply_fixture_result(&previous, Err(error.clone()));
            assert_eq!(items, previous);
            assert_eq!(status, FeedStatus::Error(error));
        }
    }

    #[test]
    fn contract_rejection_does_not_enter_the_feed() {
        let mut batch = parse_rust_blog(&RustBlogFeed::Main, RSS_FIXTURE, CrawlLimits::default())
            .expect("RSS fixture should parse");
        batch.items[0].item.url = "javascript:alert(1)".to_owned();
        let error = project_batches_to_feed(
            &[
                batch,
                parse_hackernews("hackernews", HACKERNEWS_FIXTURE, CrawlLimits::default())
                    .expect("Hacker News fixture should parse"),
            ],
            OBSERVED_AT_MILLIS,
            "offline-crawler-fixture",
            "crawler fixture",
        )
        .expect_err("unsafe URL must fail contract validation");
        assert!(error.contains("crawler source contract validation failed"));
    }
}
