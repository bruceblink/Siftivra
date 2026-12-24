//! Synthetic SourceRegistry to UI opt-in boundary.
//!
//! This scene uses an approved and explicitly opted-in synthetic RSS source.
//! Its injected read-only GET returns local bytes and never opens a socket.

use std::sync::Arc;
use std::time::Instant;

use siftivra_crawler::{
    CrawlerHttpResponse, CrawlerSourceKind, ResponseValidators, SourceEndpointPolicy, SourcePolicy,
    SourceRegistry, SourceRightsStatus,
};
use siftivra_crawler_transport::{CrawlerGet, CrawlerRequestId, CrawlerRuntime, TransportError};

use crate::crawler_catalog::synthetic_approved_opted_in_sources;
use crate::feed::{ALL_SOURCES, FeedStatus};
use crate::state::{State, Workspace};

const SYNTHETIC_NOW_MILLIS: u64 = 1_700_000_000_000;
const SYNTHETIC_OBSERVED_AT_MILLIS: u64 = 1_797_735_600_000;
const SYNTHETIC_ENDPOINT_URL: &str = "https://fixture.example/releases.xml";
const SYNTHETIC_RSS: &[u8] = br#"<rss version="2.0"><channel>
  <title>Synthetic crawler source</title>
  <item><guid>synthetic-rss-1</guid><title>Collected from a synthetic RSS source</title><link>https://fixture.example/articles/one</link><pubDate>2026-12-20T02:20:00Z</pubDate></item>
</channel></rss>"#;

fn approved_opted_in_registry() -> Result<SourceRegistry, String> {
    let mut source = SourcePolicy::new("synthetic-rss", "Synthetic RSS");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            "synthetic-rss",
            "release-fixture",
            SYNTHETIC_ENDPOINT_URL,
            CrawlerSourceKind::Rss,
        ))
        .map_err(|error| format!("synthetic endpoint policy failed: {error}"))?;

    let mut registry = SourceRegistry::default();
    registry
        .register(source)
        .map_err(|error| format!("synthetic source registration failed: {error}"))?;
    registry
        .transition_status("synthetic-rss", SourceRightsStatus::Reviewed)
        .map_err(|error| format!("synthetic review transition failed: {error}"))?;
    registry
        .transition_status("synthetic-rss", SourceRightsStatus::Approved)
        .map_err(|error| format!("synthetic approval transition failed: {error}"))?;
    registry
        .opt_in("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS)
        .map_err(|error| format!("synthetic opt-in failed: {error}"))?;
    registry
        .endpoint_for_schedule("synthetic-rss", "release-fixture", SYNTHETIC_NOW_MILLIS)
        .map_err(|error| format!("synthetic scheduling boundary failed: {error}"))?;
    Ok(registry)
}

fn synthetic_runtime_with_getter(getter: Arc<dyn CrawlerGet>) -> Result<CrawlerRuntime, String> {
    CrawlerRuntime::from_registry_with_getter(
        approved_opted_in_registry()?,
        "synthetic-rss",
        "release-fixture",
        SYNTHETIC_NOW_MILLIS,
        getter,
    )
    .map_err(|error| format!("synthetic crawler runtime failed: {error}"))
}

#[derive(Debug)]
struct SyntheticRssGet;

impl CrawlerGet for SyntheticRssGet {
    fn get(
        &self,
        _request_id: Option<CrawlerRequestId>,
        endpoint: &siftivra_crawler::CrawlerEndpoint,
        _validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        if endpoint.url != SYNTHETIC_ENDPOINT_URL {
            return Err(TransportError::InvalidUrl);
        }
        Ok(CrawlerHttpResponse::ok(endpoint.url.clone(), SYNTHETIC_RSS))
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}

    fn fence(&self, _request_id: CrawlerRequestId) {}
}

pub(crate) fn crawler_opt_in_fixture_scene(state: &mut State) {
    crawler_opt_in_fixture_scene_with_getter(state, Arc::new(SyntheticRssGet));
}

pub(crate) fn crawler_opt_in_fixture_scene_with_getter(
    state: &mut State,
    getter: Arc<dyn CrawlerGet>,
) {
    let started = Instant::now();
    crawler_opt_in_fixture_scene_with_clock(state, getter, move || {
        SYNTHETIC_NOW_MILLIS
            .saturating_add(started.elapsed().as_millis().try_into().unwrap_or(u64::MAX))
    });
}

fn crawler_opt_in_fixture_scene_with_clock(
    state: &mut State,
    getter: Arc<dyn CrawlerGet>,
    clock: impl Fn() -> u64 + Send + Sync + 'static,
) {
    state.cancel_remote_refresh();
    state.cancel_crawler_refresh();
    state.clear_history_results();
    state.use_local_reading_scope();
    let result = synthetic_runtime_with_getter(getter);
    match result {
        Ok(runtime) => {
            state.crawler_catalog = synthetic_approved_opted_in_sources();
            state.source_options.clear();
            state.feed_items.clear();
            state.selected_source = ALL_SOURCES.to_owned();
            state.selected_item = None;
            state.workspace = Workspace::Feed;
            state.install_crawler_fixture_scoped(
                vec![crate::crawler_batch::CrawlerEndpointRequest {
                    runtime,
                    source_id: "synthetic-rss".to_owned(),
                    endpoint_id: "release-fixture".to_owned(),
                    now_millis: SYNTHETIC_NOW_MILLIS,
                }],
                SYNTHETIC_OBSERVED_AT_MILLIS,
                false,
                false,
                Some(Arc::new(crate::crawler_batch::CrawlerRefreshScope::new(
                    clock,
                ))),
            );
        }
        Err(error) => {
            state.feed_items.clear();
            state.source_options.clear();
            state.selected_item = None;
            state.status = FeedStatus::CrawlerError(error);
            state.refreshed = false;
        }
    }
    state.workspace = Workspace::Feed;
}

#[cfg(test)]
#[path = "crawler_opt_in_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "crawler_refresh_state_tests.rs"]
mod refresh_state_tests;
