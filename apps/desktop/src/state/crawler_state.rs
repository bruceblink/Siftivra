use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::JoinHandle;

use siftivra_crawler_transport::CrawlerRuntime;

use crate::crawler_batch::{CrawlerEndpointRequest, CrawlerRequestSpec, MAX_ENDPOINTS_PER_REFRESH};
use crate::crawler_worker::{CrawlerWorker, CrawlerWorkerEvent, TaskId, WorkerTerminal};
use crate::feed::{ALL_SOURCES, FeedStatus, source_options_for_items};
use crate::remote_feed_result::RemoteFeedResult;

use super::State;

const MAX_TRACKED_REQUESTS: usize = 3;

impl State {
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
        self.cancel_crawler_refresh();
        let Some(ticket) = self.crawler_refresh.start() else {
            self.status = FeedStatus::CrawlerError("refresh sequence exhausted".to_owned());
            return;
        };
        if endpoints.is_empty() || endpoints.len() > MAX_ENDPOINTS_PER_REFRESH {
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
            match CrawlerWorker::spawn(Arc::clone(&self.remote_waker)) {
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
        let spec = CrawlerRequestSpec {
            endpoints,
            observed_at_millis,
            previous_items: self.feed_items.clone(),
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
                self.crawler_controls.push(control);
                self.crawler_previous_status = Some(self.status.clone());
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
        self.apply_crawler_result(event.result);
        true
    }

    pub(crate) fn cancel_crawler_refresh(&mut self) {
        self.crawler_refresh.cancel();
        self.cancel_crawler_requests();
        self.crawler_select_first = false;
        if matches!(self.status, FeedStatus::CrawlerLoading) {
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
        self.crawler_previous_status = None;
        let select_first = std::mem::take(&mut self.crawler_select_first);
        match result {
            Ok(RemoteFeedResult::Complete(items)) => {
                self.feed_items = items;
                self.source_options = source_options_for_items(&self.feed_items);
                self.selected_source = ALL_SOURCES.to_owned();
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
                self.feed_items = items;
                self.source_options = source_options_for_items(&self.feed_items);
                self.selected_source = ALL_SOURCES.to_owned();
                self.status = FeedStatus::Stale;
                self.restore_feed_scroll_after_items_change();
                if select_first {
                    self.selected_item = self.feed_items.first().map(|item| item.id.clone());
                } else {
                    self.retain_selected_item();
                }
            }
            Ok(RemoteFeedResult::Degraded(degraded)) => {
                self.status = FeedStatus::RemoteDegraded(degraded);
            }
            Err(error) => self.status = FeedStatus::CrawlerError(error),
        }
    }

    pub(crate) fn prepare_crawler_quit(&mut self) {
        self.cancel_crawler_refresh();
        if let Some(worker) = &self.crawler_worker {
            worker.request_stop();
        }
    }

    pub(crate) fn take_crawler_worker_join(
        &mut self,
    ) -> Option<(TaskId, usize, Receiver<WorkerTerminal>, JoinHandle<()>)> {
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
