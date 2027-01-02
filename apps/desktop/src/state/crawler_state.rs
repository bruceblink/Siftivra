use std::sync::Arc;

#[cfg(test)]
use siftivra_crawler_transport::CrawlerRuntime;

use crate::crawler_batch::{
    CrawlerBatchError, CrawlerEndpointRequest, CrawlerRefreshScope, CrawlerRequestSpec,
    DiscoveryMode, MAX_ENDPOINTS_PER_REFRESH,
};
use crate::crawler_worker::{CrawlerJoin, CrawlerWorker, CrawlerWorkerEvent};
use crate::feed::{ALL_SOURCES, FeedStatus, SourceOption, source_options_for_items};
use crate::remote_feed_result::RemoteFeedResult;

use super::State;

#[cfg(test)]
#[path = "crawler_state/feed_time_tests.rs"]
mod feed_time_tests;

const MAX_TRACKED_REQUESTS: usize = 3;

/// The explicit synthetic scene keeps its endpoint definitions across refreshes.
pub(crate) struct CrawlerFixture {
    endpoints: Vec<CrawlerEndpointRequest>,
    discovery: DiscoveryMode,
    observed_at_millis: u64,
    pending_source: Option<String>,
    pending_time_ms: Option<u64>,
    source_items: std::collections::BTreeMap<String, Vec<siftivra_core::feed::FeedItem>>,
    merged_items: Vec<siftivra_core::feed::FeedItem>,
    refresh_scope: Option<Arc<CrawlerRefreshScope>>,
    discovery_ids: Option<siftivra_crawler::HackerNewsStoryIds>,
    discovery_limit: Option<usize>,
}

impl State {
    pub(crate) fn install_crawler_fixture(
        &mut self,
        endpoints: Vec<CrawlerEndpointRequest>,
        observed_at_millis: u64,
        select_first: bool,
    ) {
        self.install_crawler_fixture_with_discovery(
            endpoints,
            observed_at_millis,
            select_first,
            false,
        );
    }

    pub(crate) fn install_crawler_fixture_with_discovery(
        &mut self,
        endpoints: Vec<CrawlerEndpointRequest>,
        observed_at_millis: u64,
        select_first: bool,
        hackernews_discovery: bool,
    ) {
        self.install_crawler_fixture_scoped(
            endpoints,
            observed_at_millis,
            select_first,
            hackernews_discovery,
            None,
        );
    }

    /// Installs a single synthetic RSS endpoint with a clock for repeat requests.
    pub(crate) fn install_crawler_fixture_scoped(
        &mut self,
        endpoints: Vec<CrawlerEndpointRequest>,
        observed_at_millis: u64,
        select_first: bool,
        hackernews_discovery: bool,
        refresh_scope: Option<Arc<CrawlerRefreshScope>>,
    ) {
        self.install_crawler_fixture_mode(
            endpoints,
            observed_at_millis,
            select_first,
            if hackernews_discovery {
                DiscoveryMode::HackerNews
            } else {
                DiscoveryMode::None
            },
            refresh_scope,
        );
    }

    /// Installs the synthetic scene with an explicit bounded discovery mode.
    pub(crate) fn install_crawler_fixture_mode(
        &mut self,
        endpoints: Vec<CrawlerEndpointRequest>,
        observed_at_millis: u64,
        select_first: bool,
        discovery: DiscoveryMode,
        refresh_scope: Option<Arc<CrawlerRefreshScope>>,
    ) {
        self.clear_feed_new_items();
        self.select_feed_column(crate::state::FeedColumnFilter::All);
        self.select_feed_type(crate::state::FeedTypeFilter::All);
        self.remote_feed_endpoint = None;
        self.remote_feed_node = None;
        self.retained_feed_source_fallback = false;
        self.remote_source_directory = None;
        self.remote_source_directory_node = None;
        self.remote_source_catalog = None;
        self.displayed_source_catalog = None;
        self.discover_return_view = None;
        let ids = endpoints
            .iter()
            .map(|endpoint| endpoint.source_id.clone())
            .collect::<std::collections::BTreeSet<_>>();
        self.source_options = ids
            .into_iter()
            .map(|id| SourceOption {
                name: id.clone(),
                id,
            })
            .collect();
        self.crawler_fixture = Some(CrawlerFixture {
            endpoints: endpoints.clone(),
            discovery,
            observed_at_millis,
            pending_source: None,
            pending_time_ms: None,
            source_items: Default::default(),
            merged_items: Vec::new(),
            refresh_scope,
            discovery_ids: None,
            discovery_limit: None,
        });
        self.begin_crawler_batch_refresh(endpoints, observed_at_millis, select_first);
        if matches!(self.status, FeedStatus::CrawlerLoading) {
            self.crawler_fixture.as_mut().unwrap().pending_source = Some(ALL_SOURCES.to_owned());
        }
    }

    /// Starts the selected synthetic source or the complete scene batch.
    pub(crate) fn refresh_crawler_fixture(&mut self, all: bool) -> bool {
        let Some(fixture) = &self.crawler_fixture else {
            return false;
        };
        let source = if all {
            ALL_SOURCES.to_owned()
        } else {
            self.selected_source.clone()
        };
        let endpoints = fixture
            .endpoints
            .iter()
            .filter(|endpoint| source == ALL_SOURCES || endpoint.source_id == source)
            .cloned()
            .map(|mut endpoint| {
                if let Some(scope) = &fixture.refresh_scope {
                    endpoint.now_millis = scope.now();
                }
                endpoint
            })
            .collect();
        let observed = fixture.observed_at_millis;
        if all {
            let ids = fixture
                .endpoints
                .iter()
                .map(|endpoint| endpoint.source_id.clone())
                .collect::<std::collections::BTreeSet<_>>();
            self.source_options = ids
                .into_iter()
                .map(|id| SourceOption {
                    name: id.clone(),
                    id,
                })
                .collect();
            self.selected_source = ALL_SOURCES.to_owned();
        }
        self.begin_crawler_batch_refresh(endpoints, observed, false);
        if matches!(self.status, FeedStatus::CrawlerLoading) {
            self.crawler_fixture.as_mut().unwrap().pending_source = Some(source);
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn begin_crawler_refresh(
        &mut self,
        runtime: CrawlerRuntime,
        source_id: &str,
        endpoint_id: &str,
        now_millis: u64,
        observed_at_millis: u64,
    ) {
        self.begin_crawler_batch_refresh(
            vec![CrawlerEndpointRequest {
                runtime,
                source_id: source_id.to_owned(),
                endpoint_id: endpoint_id.to_owned(),
                now_millis,
            }],
            observed_at_millis,
            false,
        );
    }

    pub(crate) fn begin_crawler_batch_refresh(
        &mut self,
        endpoints: Vec<CrawlerEndpointRequest>,
        observed_at_millis: u64,
        select_first: bool,
    ) {
        let request_time_ms = super::current_time_ms() as u64;
        self.cancel_crawler_refresh();
        let Some(ticket) = self.crawler_refresh.start() else {
            self.status = FeedStatus::CrawlerError("refresh sequence exhausted".to_owned());
            return;
        };
        let discovery = self
            .crawler_fixture
            .as_ref()
            .map_or(DiscoveryMode::None, |fixture| fixture.discovery);
        let max_endpoints = match discovery {
            DiscoveryMode::HackerNews => {
                crate::crawler_hackernews_discovery::MAX_REGISTERED_ENDPOINTS
            }
            DiscoveryMode::MixedHackerNews => {
                crate::crawler_hackernews_discovery::MAX_MIXED_REGISTERED_ENDPOINTS
            }
            DiscoveryMode::None => MAX_ENDPOINTS_PER_REFRESH,
        };
        if endpoints.is_empty() || endpoints.len() > max_endpoints {
            self.crawler_refresh.settle(ticket);
            self.status = FeedStatus::CrawlerError(
                "crawler endpoint count is outside the batch limit".to_owned(),
            );
            return;
        }
        if self.crawler_controls.len() >= MAX_TRACKED_REQUESTS {
            self.crawler_refresh.settle(ticket);
            self.status =
                FeedStatus::CrawlerError("crawler worker command queue is full".to_owned());
            return;
        }
        if self.crawler_worker.is_none() {
            match CrawlerWorker::spawn(
                Arc::clone(&self.remote_waker),
                self.crawler_supervisor.clone(),
            ) {
                Ok(worker) => self.crawler_worker = Some(worker),
                Err(error) => {
                    self.crawler_refresh.settle(ticket);
                    self.status = FeedStatus::CrawlerError(error);
                    return;
                }
            }
        }
        let worker = self
            .crawler_worker
            .as_ref()
            .expect("crawler worker was started");
        let request_discovery = if discovery == DiscoveryMode::MixedHackerNews
            && !endpoints
                .iter()
                .any(|endpoint| endpoint.source_id == siftivra_crawler::HACKERNEWS_SOURCE_ID)
        {
            DiscoveryMode::None
        } else {
            discovery
        };
        let spec = CrawlerRequestSpec {
            endpoints,
            discovery: request_discovery,
            observed_at_millis,
            previous_items: self.crawler_fixture.as_ref().map_or_else(
                || self.feed_items.clone(),
                |fixture| fixture.source_items.values().flatten().cloned().collect(),
            ),
            retain_source_items: self.crawler_fixture.is_some(),
            refresh_scope: self
                .crawler_fixture
                .as_ref()
                .and_then(|fixture| fixture.refresh_scope.clone()),
            discovery_ids: self
                .crawler_fixture
                .as_ref()
                .and_then(|fixture| fixture.discovery_ids.clone()),
            cached_source_ids: self
                .crawler_fixture
                .as_ref()
                .map_or_else(Default::default, |fixture| {
                    fixture.source_items.keys().cloned().collect()
                }),
        };
        let control = match worker.new_request_control(ticket, &spec) {
            Ok(control) => control,
            Err(error) => {
                self.crawler_refresh.settle(ticket);
                self.status = FeedStatus::CrawlerError(error);
                return;
            }
        };
        let submit = worker.submit(&control, spec);
        match submit {
            Ok(()) => {
                if let Some(fixture) = &mut self.crawler_fixture {
                    fixture.pending_time_ms = Some(request_time_ms);
                }
                self.crawler_controls.push(control);
                if !matches!(self.status, FeedStatus::CrawlerNotDue { .. })
                    || self.crawler_previous_status.is_none()
                {
                    self.crawler_previous_status = Some(self.status.clone());
                }
                self.crawler_select_first = select_first;
                self.status = FeedStatus::CrawlerLoading;
            }
            Err(error) => {
                self.crawler_refresh.settle(ticket);
                self.status = FeedStatus::CrawlerError(error.to_owned());
            }
        }
    }

    pub(crate) fn poll_crawler_worker(&mut self) -> bool {
        let event = match self.crawler_worker.as_ref().map(CrawlerWorker::try_event) {
            Some(Ok(Some(event))) => event,
            Some(Err(error)) => {
                self.crawler_refresh.cancel();
                if matches!(self.status, FeedStatus::CrawlerLoading) {
                    self.status = FeedStatus::CrawlerError(error.to_owned());
                    return true;
                }
                return false;
            }
            _ => return false,
        };
        self.accept_crawler_event(event)
    }

    fn accept_crawler_event(&mut self, event: CrawlerWorkerEvent) -> bool {
        self.crawler_controls
            .retain(|control| control.request_id != event.request_id);
        if !self.crawler_refresh.settle(event.ticket) {
            return false;
        }
        let complete = matches!(&event.result, Ok(RemoteFeedResult::Complete(_)));
        match event.result {
            Err(CrawlerBatchError::NotDue {
                retry_at_millis,
                now_millis,
            }) => {
                self.crawler_select_first = false;
                if let Some(fixture) = &mut self.crawler_fixture {
                    fixture.pending_source = None;
                    fixture.pending_time_ms = None;
                }
                self.status = FeedStatus::CrawlerNotDue {
                    retry_after_millis: retry_at_millis.saturating_sub(now_millis),
                };
            }
            Err(CrawlerBatchError::Failed(error)) => self.apply_crawler_result(Err(error)),
            Ok(result) => self.apply_crawler_result(Ok(result)),
        }
        if complete
            && matches!(self.status, FeedStatus::Refreshed)
            && let Some(accepted) = event.refresh_state
            && let Some(fixture) = &mut self.crawler_fixture
            && fixture
                .refresh_scope
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, &accepted.scope))
        {
            if fixture.discovery == DiscoveryMode::MixedHackerNews
                && accepted
                    .endpoints
                    .iter()
                    .any(|endpoint| endpoint.source_id == siftivra_crawler::HACKERNEWS_SOURCE_ID)
            {
                fixture.discovery_limit = Some(
                    if accepted.endpoints.iter().all(|endpoint| {
                        endpoint.source_id == siftivra_crawler::HACKERNEWS_SOURCE_ID
                    }) {
                        crate::crawler_hackernews_discovery::MAX_MIXED_HN_ITEMS
                    } else {
                        1
                    },
                );
            }
            if let Some(ids) = accepted.discovery_ids {
                fixture.discovery_ids = Some(ids);
            }
            for accepted in accepted.endpoints {
                if let Some(endpoint) = fixture.endpoints.iter_mut().find(|endpoint| {
                    endpoint.source_id == accepted.source_id
                        && endpoint.endpoint_id == accepted.endpoint_id
                }) {
                    endpoint.runtime = accepted.runtime;
                }
            }
        }
        true
    }

    /// Describes a successful preview when the batch budget limited HN items.
    pub(crate) fn crawler_discovery_note(&self) -> Option<String> {
        if self.selected_source != ALL_SOURCES
            && self.selected_source != siftivra_crawler::HACKERNEWS_SOURCE_ID
        {
            return None;
        }
        let fixture = self.crawler_fixture.as_ref()?;
        let limit = fixture.discovery_limit?;
        let count = fixture.discovery_ids.as_ref()?.ids.len();
        if self.selected_source == siftivra_crawler::HACKERNEWS_SOURCE_ID {
            return (count > 0).then(|| format!("HN: first {} of {count}", limit.min(count)));
        }
        (count > limit).then(|| {
            if limit == 1 {
                format!("HN: first {limit} of {count} · select HN")
            } else {
                format!("HN: first {limit} of {count}")
            }
        })
    }

    pub(crate) fn cancel_crawler_refresh(&mut self) {
        self.crawler_refresh.cancel();
        self.cancel_crawler_requests();
        self.crawler_select_first = false;
        if let Some(fixture) = &mut self.crawler_fixture {
            fixture.pending_source = None;
            fixture.pending_time_ms = None;
        }
        if matches!(
            self.status,
            FeedStatus::CrawlerLoading | FeedStatus::CrawlerNotDue { .. }
        ) {
            self.status = self
                .crawler_previous_status
                .take()
                .unwrap_or(FeedStatus::Idle);
        } else {
            self.crawler_previous_status = None;
        }
    }

    fn cancel_crawler_requests(&mut self) {
        for control in &self.crawler_controls {
            control.cancel_and_fence();
        }
    }

    fn apply_crawler_result(&mut self, result: Result<RemoteFeedResult, String>) {
        let request_time_ms = self
            .crawler_fixture
            .as_mut()
            .and_then(|fixture| fixture.pending_time_ms.take())
            .unwrap_or_else(|| super::current_time_ms() as u64);
        self.apply_crawler_result_at(result, request_time_ms);
    }

    fn apply_crawler_result_at(&mut self, result: Result<RemoteFeedResult, String>, now_ms: u64) {
        self.crawler_previous_status = None;
        let select_first = std::mem::take(&mut self.crawler_select_first);
        let source = self
            .crawler_fixture
            .as_mut()
            .and_then(|fixture| fixture.pending_source.take());
        match result {
            Ok(RemoteFeedResult::Complete(items)) => {
                if let Some(source) = source.as_deref() {
                    if let Err(error) = self.apply_crawler_fixture_items(source, items) {
                        self.status = FeedStatus::CrawlerError(error);
                        return;
                    }
                } else {
                    self.feed_items = items;
                }
                if source.is_none() {
                    self.source_options = source_options_for_items(&self.feed_items);
                    self.selected_source = ALL_SOURCES.to_owned();
                }
                self.apply_crawler_time_range(now_ms);
                self.status = FeedStatus::Refreshed;
                self.refreshed = true;
                self.restore_feed_scroll_after_items_change();
                if select_first {
                    self.selected_item = self.feed_items.first().map(|item| item.id.clone());
                } else {
                    self.retain_selected_item();
                }
            }
            Ok(RemoteFeedResult::Stale(items)) => {
                if let Some(source) = source.as_deref() {
                    if let Err(error) = self.apply_crawler_fixture_items(source, items) {
                        self.status = FeedStatus::CrawlerError(error);
                        return;
                    }
                } else {
                    self.feed_items = items;
                }
                if source.is_none() {
                    self.source_options = source_options_for_items(&self.feed_items);
                    self.selected_source = ALL_SOURCES.to_owned();
                }
                self.apply_crawler_time_range(now_ms);
                self.status = FeedStatus::Stale;
                self.restore_feed_scroll_after_items_change();
                if select_first {
                    self.selected_item = self.feed_items.first().map(|item| item.id.clone());
                } else {
                    self.retain_selected_item();
                }
            }
            Ok(RemoteFeedResult::Degraded(mut degraded)) => {
                // The displayed Feed remains intact even when the new scene has no snapshot yet.
                degraded.items = self.feed_items.clone();
                self.status = FeedStatus::RemoteDegraded(degraded);
            }
            Err(error) => self.status = FeedStatus::CrawlerError(error),
        }
    }

    /// Filter the displayed snapshot after updating the full per-source cache.
    fn apply_crawler_time_range(&mut self, now_ms: u64) {
        let items = std::mem::take(&mut self.feed_items);
        self.feed_items = self.filter_fixture_time(items, now_ms);
        self.displayed_feed_time_range = Some(self.feed_time_range);
    }

    fn apply_crawler_fixture_items(
        &mut self,
        source: &str,
        items: Vec<siftivra_core::feed::FeedItem>,
    ) -> Result<(), String> {
        let fixture = self
            .crawler_fixture
            .as_mut()
            .ok_or("crawler fixture is unavailable")?;
        let mut sources = fixture.source_items.clone();
        if source == ALL_SOURCES {
            sources.clear();
            for endpoint in &fixture.endpoints {
                sources.entry(endpoint.source_id.clone()).or_default();
            }
        } else {
            sources.insert(source.to_owned(), Vec::new());
        }
        for item in items {
            for id in &item.source_ids {
                sources.entry(id.clone()).or_default().push(item.clone());
            }
        }
        let merged = crate::crawler_projection::project_items_to_feed(
            sources.values().flatten().cloned().collect(),
            "crawler-refresh",
            "crawler refresh",
        )?;
        fixture.source_items = sources;
        fixture.merged_items = merged.clone();
        self.feed_items = merged;
        Ok(())
    }

    pub(crate) fn prepare_crawler_quit(&mut self) {
        if let Some(preview) = &mut self.briefing.preview {
            preview.cancel();
        }
        self.cancel_crawler_refresh();
        if let Some(worker) = &self.crawler_worker {
            worker.request_stop();
        }
    }

    pub(crate) fn take_crawler_worker_join(&mut self) -> Option<CrawlerJoin> {
        self.crawler_worker.take().map(CrawlerWorker::into_join)
    }

    pub(crate) fn crawler_waker_ready(&self) -> bool {
        self.crawler_worker
            .as_ref()
            .is_some_and(CrawlerWorker::has_pending_result)
    }

    #[cfg(test)]
    pub(crate) fn wait_and_poll_crawler_worker(
        &mut self,
        timeout: std::time::Duration,
    ) -> Result<bool, &'static str> {
        let worker = self
            .crawler_worker
            .as_ref()
            .ok_or("crawler worker was not started")?;
        let event = worker.wait_event(timeout)?;
        Ok(self.accept_crawler_event(event))
    }
}
