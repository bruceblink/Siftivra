//! Offline all-source crawler integration for the desktop UI.
//!
//! This scene exercises every first-party parser with bounded synthetic input.
//! It is separate from the product `refreshed` scene so the approved UI-015
//! fixture and its visual baseline stay stable while crawler coverage expands.

use std::collections::BTreeMap;
use std::sync::Arc;

use siftivra_core::feed::FeedItem;
use siftivra_crawler::{
    CrawlLimits, CrawlerEndpoint, CrawlerHttpResponse, CrawlerSourceKind, HACKERNEWS_SOURCE_ID,
    HackerNewsRequestPlan, ResponseValidators, RustBlogFeed, SourceEndpointPolicy, SourcePolicy,
    SourceRegistry, SourceRightsStatus, parse_github_commit_api, parse_github_release_api,
    parse_hackernews_item_responses, parse_hackernews_story_ids, parse_rust_blog,
};
use siftivra_crawler_transport::{CrawlerGet, CrawlerRequestId, CrawlerRuntime, TransportError};

use crate::crawler_batch::CrawlerEndpointRequest;
use crate::crawler_projection::project_batches_to_feed;
use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

const OBSERVED_AT_MILLIS: u64 = 1_797_735_600_000;
const SYNTHETIC_NOW_MILLIS: u64 = 1_700_000_000_000;

const HACKERNEWS_TOPSTORIES: &[u8] = br#"[301,302]"#;
const HACKERNEWS_ITEM_301: &[u8] = br#"{
  "id": 301,
  "type": "story",
  "title": "A bounded Hacker News crawler",
  "url": "https://example.test/articles/hackernews-bounded",
  "time": 1797735000
}"#;
const HACKERNEWS_ITEM_302: &[u8] = br#"{
  "id": 302,
  "type": "story",
  "title": "Rust keeps source adapters explicit",
  "url": "https://example.test/articles/rust-source-adapters",
  "time": 1797734900
}"#;

const RUST_BLOG_MAIN: &[u8] = br#"
<rss version="2.0"><channel><item>
  <guid>rust-main-1</guid><title>Rust main feed fixture</title>
  <link>https://blog.rust-lang.org/2026/12/20/main-feed.html</link>
  <pubDate>2026-12-20T03:10:00Z</pubDate>
</item></channel></rss>
"#;
const RUST_BLOG_INSIDE: &[u8] = br#"
<feed xmlns="http://www.w3.org/2005/Atom"><entry>
  <id>rust-inside-1</id><title>Inside Rust feed fixture</title>
  <link href="https://blog.rust-lang.org/inside-rust/2026/12/20/inside.html"/>
  <updated>2026-12-20T03:05:00Z</updated>
</entry></feed>
"#;

const GITHUB_RELEASES: &[u8] = br#"[
  {
    "id": 401,
    "tag_name": "v4.0.1",
    "name": "Siftivra release fixture",
    "html_url": "https://github.com/Example/Repo/releases/tag/v4.0.1",
    "published_at": "2026-12-20T03:00:00Z",
    "draft": false,
    "prerelease": false
  }
]"#;
const GITHUB_COMMITS: &[u8] = br#"[
  {
    "sha": "commit-fixture-402",
    "html_url": "https://github.com/Example/Repo/commit/commit-fixture-402",
    "commit": {
      "message": "Keep crawler source identity stable\n\nBody is not retained.",
      "author": {"name": "Fixture Author", "date": "2026-12-20T02:55:00Z"}
    }
  }
]"#;

#[derive(Clone, Copy, Debug)]
struct SyntheticEndpoint {
    source_id: &'static str,
    label: &'static str,
    endpoint_id: &'static str,
    url: &'static str,
    kind: CrawlerSourceKind,
    body: &'static [u8],
}

// These endpoints exist only in the local scene. Their approvals do not
// change the reviewed catalog or authorize requests to the named providers.
const SYNTHETIC_ENDPOINTS: [SyntheticEndpoint; 6] = [
    SyntheticEndpoint {
        source_id: HACKERNEWS_SOURCE_ID,
        label: "Synthetic Hacker News",
        endpoint_id: "item-301",
        url: "https://fixture.example/hackernews/301.json",
        kind: CrawlerSourceKind::HackerNews,
        body: HACKERNEWS_ITEM_301,
    },
    SyntheticEndpoint {
        source_id: HACKERNEWS_SOURCE_ID,
        label: "Synthetic Hacker News",
        endpoint_id: "item-302",
        url: "https://fixture.example/hackernews/302.json",
        kind: CrawlerSourceKind::HackerNews,
        body: HACKERNEWS_ITEM_302,
    },
    SyntheticEndpoint {
        source_id: "rust-blog",
        label: "Synthetic Rust Blog",
        endpoint_id: "main",
        url: "https://fixture.example/rust/main.xml",
        kind: CrawlerSourceKind::Rss,
        body: RUST_BLOG_MAIN,
    },
    SyntheticEndpoint {
        source_id: "rust-blog-inside-rust",
        label: "Synthetic Inside Rust",
        endpoint_id: "inside",
        url: "https://fixture.example/rust/inside.xml",
        kind: CrawlerSourceKind::Atom,
        body: RUST_BLOG_INSIDE,
    },
    SyntheticEndpoint {
        source_id: "github-release",
        label: "Synthetic GitHub releases",
        endpoint_id: "releases",
        url: "https://fixture.example/github/releases.json",
        kind: CrawlerSourceKind::GitHubReleaseApi,
        body: GITHUB_RELEASES,
    },
    SyntheticEndpoint {
        source_id: "github-commit",
        label: "Synthetic GitHub commits",
        endpoint_id: "commits",
        url: "https://fixture.example/github/commits.json",
        kind: CrawlerSourceKind::GitHubCommitApi,
        body: GITHUB_COMMITS,
    },
];

// The Discover preview registers each synthetic endpoint separately. A topstories
// response can select only these five approved item endpoints.
const DISCOVER_ENDPOINTS: [SyntheticEndpoint; 10] = [
    SyntheticEndpoint {
        source_id: HACKERNEWS_SOURCE_ID,
        label: "Synthetic Hacker News",
        endpoint_id: "topstories",
        url: "https://fixture.example/hackernews/topstories.json",
        kind: CrawlerSourceKind::HackerNewsTopStories,
        body: br#"[301,302,301]"#,
    },
    SYNTHETIC_ENDPOINTS[0],
    SYNTHETIC_ENDPOINTS[1],
    SyntheticEndpoint {
        source_id: HACKERNEWS_SOURCE_ID,
        label: "Synthetic Hacker News",
        endpoint_id: "item-303",
        url: "https://fixture.example/hackernews/303.json",
        kind: CrawlerSourceKind::HackerNews,
        body: br#"{"id":303,"type":"story","title":"A third synthetic story","url":"https://example.test/articles/story-303","time":1797734800}"#,
    },
    SyntheticEndpoint {
        source_id: HACKERNEWS_SOURCE_ID,
        label: "Synthetic Hacker News",
        endpoint_id: "item-304",
        url: "https://fixture.example/hackernews/304.json",
        kind: CrawlerSourceKind::HackerNews,
        body: br#"{"id":304,"type":"story","title":"A fourth synthetic story","url":"https://example.test/articles/story-304","time":1797734700}"#,
    },
    SyntheticEndpoint {
        source_id: HACKERNEWS_SOURCE_ID,
        label: "Synthetic Hacker News",
        endpoint_id: "item-305",
        url: "https://fixture.example/hackernews/305.json",
        kind: CrawlerSourceKind::HackerNews,
        body: br#"{"id":305,"type":"story","title":"A fifth synthetic story","url":"https://example.test/articles/story-305","time":1797734600}"#,
    },
    SYNTHETIC_ENDPOINTS[2],
    SYNTHETIC_ENDPOINTS[3],
    SYNTHETIC_ENDPOINTS[4],
    SYNTHETIC_ENDPOINTS[5],
];

#[derive(Debug)]
struct SyntheticSourcesGet;

impl CrawlerGet for SyntheticSourcesGet {
    fn get(
        &self,
        _request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        _validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let fixture = DISCOVER_ENDPOINTS
            .iter()
            .find(|fixture| fixture.url == endpoint.url)
            .ok_or(TransportError::InvalidUrl)?;
        Ok(CrawlerHttpResponse::ok(endpoint.url.clone(), fixture.body))
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
}

fn synthetic_registry(endpoints: &[SyntheticEndpoint]) -> Result<SourceRegistry, String> {
    let mut policies = BTreeMap::new();
    for endpoint in endpoints {
        let source = policies
            .entry(endpoint.source_id)
            .or_insert_with(|| SourcePolicy::new(endpoint.source_id, endpoint.label));
        source
            .add_endpoint(SourceEndpointPolicy::new(
                endpoint.source_id,
                endpoint.endpoint_id,
                endpoint.url,
                endpoint.kind,
            ))
            .map_err(|error| format!("synthetic endpoint policy failed: {error}"))?;
    }
    let mut registry = SourceRegistry::default();
    for (source_id, source) in policies {
        registry
            .register(source)
            .map_err(|error| format!("synthetic source registration failed: {error}"))?;
        for status in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
            registry
                .transition_status(source_id, status)
                .map_err(|error| format!("synthetic source transition failed: {error}"))?;
        }
        for endpoint in endpoints
            .iter()
            .filter(|endpoint| endpoint.source_id == source_id)
        {
            registry
                .opt_in(source_id, endpoint.endpoint_id, SYNTHETIC_NOW_MILLIS)
                .map_err(|error| format!("synthetic endpoint opt-in failed: {error}"))?;
        }
    }
    Ok(registry)
}

fn synthetic_endpoint_requests(
    getter: Arc<dyn CrawlerGet>,
) -> Result<Vec<CrawlerEndpointRequest>, String> {
    endpoint_requests(&SYNTHETIC_ENDPOINTS, getter)
}

fn endpoint_requests(
    endpoints: &[SyntheticEndpoint],
    getter: Arc<dyn CrawlerGet>,
) -> Result<Vec<CrawlerEndpointRequest>, String> {
    let registry = synthetic_registry(endpoints)?;
    endpoints
        .iter()
        .map(|endpoint| {
            let runtime = CrawlerRuntime::from_registry_with_getter(
                registry.clone(),
                endpoint.source_id,
                endpoint.endpoint_id,
                SYNTHETIC_NOW_MILLIS,
                Arc::clone(&getter),
            )
            .map_err(|error| format!("synthetic crawler runtime failed: {error}"))?;
            Ok(CrawlerEndpointRequest {
                runtime,
                source_id: endpoint.source_id.to_owned(),
                endpoint_id: endpoint.endpoint_id.to_owned(),
                now_millis: SYNTHETIC_NOW_MILLIS,
            })
        })
        .collect()
}

/// Builds only the in-memory synthetic endpoints for the explicit Discover action.
pub(crate) fn mock_source_requests() -> Result<Vec<CrawlerEndpointRequest>, String> {
    mock_source_requests_with_getter(Arc::new(SyntheticSourcesGet))
}

fn mock_source_requests_with_getter(
    getter: Arc<dyn CrawlerGet>,
) -> Result<Vec<CrawlerEndpointRequest>, String> {
    endpoint_requests(&DISCOVER_ENDPOINTS, getter)
}

/// Each Discover installation owns a fresh clock and request scope.
pub(crate) fn mock_refresh_scope() -> Arc<crate::crawler_batch::CrawlerRefreshScope> {
    let started = std::time::Instant::now();
    Arc::new(crate::crawler_batch::CrawlerRefreshScope::new(move || {
        SYNTHETIC_NOW_MILLIS
            .saturating_add(started.elapsed().as_millis().try_into().unwrap_or(u64::MAX))
    }))
}

/// Loads one bounded batch from every implemented first-party source adapter.
///
/// The function never opens a socket. Each response still crosses the same
/// parser, contract projection, validation and reducer boundaries as a future
/// approved crawler runtime.
pub(crate) fn load_all_crawler_fixture_items() -> Result<Vec<FeedItem>, String> {
    let limits = CrawlLimits::default();
    let hackernews_ids = parse_hackernews_story_ids(HACKERNEWS_TOPSTORIES, limits)
        .map_err(|error| format!("Hacker News topstories parse failed: {error}"))?;
    let request_plan = HackerNewsRequestPlan::from_story_ids(&hackernews_ids, limits.max_items)
        .map_err(|error| format!("Hacker News request plan failed: {error}"))?;
    if request_plan.item_endpoints.len() != 2 {
        return Err(
            "Hacker News fixture request plan did not preserve two item endpoints".to_owned(),
        );
    }
    let hackernews = parse_hackernews_item_responses(
        HACKERNEWS_SOURCE_ID,
        &[HACKERNEWS_ITEM_301, HACKERNEWS_ITEM_302],
        limits,
    )
    .map_err(|error| format!("Hacker News item parse failed: {error}"))?;

    let rust_main = parse_rust_blog(&RustBlogFeed::Main, RUST_BLOG_MAIN, limits)
        .map_err(|error| format!("Rust Blog main parse failed: {error}"))?;
    let rust_inside = parse_rust_blog(&RustBlogFeed::InsideRust, RUST_BLOG_INSIDE, limits)
        .map_err(|error| format!("Inside Rust parse failed: {error}"))?;
    let github_release = parse_github_release_api("github-release", GITHUB_RELEASES, limits)
        .map_err(|error| format!("GitHub release parse failed: {error}"))?;
    let github_commit = parse_github_commit_api("github-commit", GITHUB_COMMITS, limits)
        .map_err(|error| format!("GitHub commit parse failed: {error}"))?;

    project_batches_to_feed(
        &[
            hackernews,
            rust_main,
            rust_inside,
            github_release,
            github_commit,
        ],
        OBSERVED_AT_MILLIS,
        "offline-all-crawler-sources",
        "all-source crawler fixture",
    )
}

/// Opens the all-source scene without changing the default product fixture.
pub(crate) fn all_sources_scene(state: &mut State) {
    all_sources_scene_with_getter(state, Arc::new(SyntheticSourcesGet));
}

fn all_sources_scene_with_getter(state: &mut State, getter: Arc<dyn CrawlerGet>) {
    state.cancel_remote_refresh();
    state.cancel_crawler_refresh();
    state.clear_history_results();
    state.use_local_reading_scope();
    state.workspace = Workspace::Feed;
    match synthetic_endpoint_requests(getter) {
        Ok(endpoints) => state.install_crawler_fixture(endpoints, OBSERVED_AT_MILLIS, true),
        Err(error) => {
            state.status = FeedStatus::CrawlerError(error);
        }
    }
}

#[cfg(test)]
#[path = "crawler_all_sources_tests.rs"]
mod tests;
