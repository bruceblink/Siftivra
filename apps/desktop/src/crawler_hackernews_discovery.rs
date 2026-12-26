//! An explicitly synthetic, one-shot Hacker News discovery scene.

use std::sync::Arc;
use std::time::Instant;

use siftivra_crawler::{
    CrawlerEndpoint, CrawlerHttpResponse, CrawlerSourceKind, ResponseValidators,
    SourceEndpointPolicy, SourcePolicy, SourceRegistry, SourceRightsStatus,
};
use siftivra_crawler_transport::{CrawlerGet, CrawlerRequestId, CrawlerRuntime, TransportError};

use crate::crawler_batch::{CrawlerEndpointRequest, CrawlerRefreshScope};
use crate::feed::FeedStatus;
use crate::state::{State, Workspace};

#[path = "crawler_hackernews_discovery/run.rs"]
mod run;
pub(crate) use run::execute_discovery;
#[path = "crawler_hackernews_discovery/mixed.rs"]
mod mixed;
pub(crate) use mixed::execute_mixed;

const SOURCE: &str = "synthetic-hackernews";
const NOW: u64 = 1_700_000_000_000;
const OBSERVED_AT: u64 = 1_797_735_600_000;
const TOP_URL: &str = "https://fixture.example/hackernews/topstories.json";
const REGISTERED_IDS: [u64; 8] = [301, 302, 303, 304, 305, 306, 307, 308];
pub(crate) const MAX_REGISTERED_ENDPOINTS: usize = REGISTERED_IDS.len() + 1;
/// Five item descriptors, topstories and four other source descriptors.
pub(crate) const MAX_MIXED_REGISTERED_ENDPOINTS: usize = 10;
pub(crate) const MAX_MIXED_HN_ITEMS: usize = crate::crawler_batch::MAX_ENDPOINTS_PER_REFRESH - 1;

fn item_url(id: u64) -> String {
    format!("https://fixture.example/hackernews/{id}.json")
}

/// Each synthetic URL is independently registered and opted in. Discovery
/// cannot authorize an ID missing from this finite set.
fn requests(getter: Arc<dyn CrawlerGet>) -> Result<Vec<CrawlerEndpointRequest>, String> {
    let mut source = SourcePolicy::new(SOURCE, "Synthetic Hacker News");
    source
        .add_endpoint(SourceEndpointPolicy::new(
            SOURCE,
            "topstories",
            TOP_URL,
            CrawlerSourceKind::HackerNewsTopStories,
        ))
        .map_err(|error| error.to_string())?;
    for id in REGISTERED_IDS {
        source
            .add_endpoint(SourceEndpointPolicy::new(
                SOURCE,
                format!("item-{id}"),
                item_url(id),
                CrawlerSourceKind::HackerNews,
            ))
            .map_err(|error| error.to_string())?;
    }
    let mut registry = SourceRegistry::default();
    registry
        .register(source)
        .map_err(|error| error.to_string())?;
    for status in [SourceRightsStatus::Reviewed, SourceRightsStatus::Approved] {
        registry
            .transition_status(SOURCE, status)
            .map_err(|error| error.to_string())?;
    }
    let endpoint_ids = std::iter::once("topstories".to_owned())
        .chain(REGISTERED_IDS.map(|id| format!("item-{id}")));
    let mut requests = Vec::new();
    for endpoint_id in endpoint_ids {
        registry
            .opt_in(SOURCE, &endpoint_id, NOW)
            .map_err(|error| error.to_string())?;
        let runtime = CrawlerRuntime::from_registry_with_getter(
            registry.clone(),
            SOURCE,
            &endpoint_id,
            NOW,
            Arc::clone(&getter),
        )
        .map_err(|error| error.to_string())?;
        requests.push(CrawlerEndpointRequest {
            runtime,
            source_id: SOURCE.to_owned(),
            endpoint_id,
            now_millis: NOW,
        });
    }
    Ok(requests)
}

#[derive(Debug)]
struct SyntheticGet;

impl CrawlerGet for SyntheticGet {
    fn get(
        &self,
        _request_id: Option<CrawlerRequestId>,
        endpoint: &CrawlerEndpoint,
        _validators: &ResponseValidators,
    ) -> Result<CrawlerHttpResponse, TransportError> {
        let body =
            if endpoint.url == TOP_URL {
                b"[301,302,301]".to_vec()
            } else {
                let Some(id) = REGISTERED_IDS
                    .into_iter()
                    .find(|id| item_url(*id) == endpoint.url)
                else {
                    return Err(TransportError::InvalidUrl);
                };
                serde_json::json!({
                "id": id, "type": "story", "title": format!("Synthetic story {id}"),
                "url": format!("https://example.test/stories/{id}"), "time": 1797735000_u64 + id,
            }).to_string().into_bytes()
            };
        Ok(CrawlerHttpResponse::ok(endpoint.url.clone(), body))
    }

    fn cancel(&self, _request_id: CrawlerRequestId) {}
    fn fence(&self, _request_id: CrawlerRequestId) {}
}

pub(crate) fn scene(state: &mut State) {
    scene_with_getter(state, Arc::new(SyntheticGet));
}

fn scene_with_getter(state: &mut State, getter: Arc<dyn CrawlerGet>) {
    let started = Instant::now();
    let scope = Arc::new(CrawlerRefreshScope::new(move || {
        NOW.saturating_add(started.elapsed().as_millis().try_into().unwrap_or(u64::MAX))
    }));
    scene_with_scope(state, getter, scope);
}

fn scene_with_scope(
    state: &mut State,
    getter: Arc<dyn CrawlerGet>,
    scope: Arc<CrawlerRefreshScope>,
) {
    state.cancel_remote_refresh();
    state.cancel_crawler_refresh();
    state.clear_history_results();
    state.use_local_reading_scope();
    state.workspace = Workspace::Feed;
    match requests(getter) {
        Ok(requests) => {
            state.install_crawler_fixture_scoped(requests, OBSERVED_AT, true, true, Some(scope))
        }
        Err(error) => state.status = FeedStatus::CrawlerError(error),
    }
}

#[cfg(test)]
#[path = "crawler_hackernews_discovery/tests.rs"]
mod tests;
