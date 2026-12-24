use std::sync::Arc;

use siftivra_crawler_transport::CrawlerRuntime;

use crate::crawler_batch::{CrawlRequest, CrawlerRefreshScope};

/// Keeps only scheduling reservations between worker commands. Accepted
/// response state comes from the UI's last accepted result, never this copy.
#[derive(Default)]
pub(super) struct Reservations {
    last: Option<(Arc<CrawlerRefreshScope>, CrawlerRuntime)>,
}

impl Reservations {
    pub(super) fn prepare(&self, request: &mut CrawlRequest) -> Result<(), String> {
        let Some(scope) = &request.spec.refresh_scope else {
            return Ok(());
        };
        let [endpoint] = request.spec.endpoints.as_mut_slice() else {
            return Err("synthetic RSS refresh requires one endpoint".to_owned());
        };
        if request.cancelled.load(std::sync::atomic::Ordering::Acquire) {
            return Err("crawler batch cancelled".to_owned());
        }
        if let Some((previous_scope, attempted)) = &self.last
            && Arc::ptr_eq(scope, previous_scope)
        {
            endpoint
                .runtime
                .retain_attempt_schedule(attempted, &endpoint.source_id, &endpoint.endpoint_id)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    /// The event carries a candidate response state. Only the UI can accept
    /// it after checking the ticket and applying the Feed snapshot.
    pub(super) fn finish(
        &mut self,
        request: &CrawlRequest,
    ) -> Option<(Arc<CrawlerRefreshScope>, CrawlerRuntime)> {
        let scope = Arc::clone(request.spec.refresh_scope.as_ref()?);
        let [endpoint] = request.spec.endpoints.as_slice() else {
            return None;
        };
        self.last = Some((Arc::clone(&scope), endpoint.runtime.clone()));
        Some((scope, endpoint.runtime.clone()))
    }
}
