use crate::feed::FeedStatus;

use super::State;

impl State {
    /// A changed source invalidates the current Feed request even if the user
    /// later returns to the same source before its response arrives.
    pub(crate) fn select_source(&mut self, source: &str) {
        if self.selected_source == source {
            return;
        }
        self.clear_feed_new_items();
        self.selected_source = source.to_owned();
        self.retained_feed_source_fallback = false;
        self.restore_feed_scroll_after_items_change();
        if self.has_feed_request() {
            self.cancel_remote_refresh();
            if self.status == FeedStatus::RemoteLoading {
                self.status = self
                    .remote_previous_status
                    .take()
                    .unwrap_or(FeedStatus::Idle);
            }
        }
        self.clear_remote_batch_failure();
        if self.crawler_fixture.is_some()
            && matches!(
                self.status,
                FeedStatus::CrawlerLoading | FeedStatus::CrawlerNotDue { .. }
            )
        {
            self.cancel_crawler_refresh();
        }
    }
}
