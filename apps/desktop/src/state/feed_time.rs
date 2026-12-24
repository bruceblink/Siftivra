use crate::feed::FeedStatus;
use siftivra_core::feed::FeedItem;
use std::time::{SystemTime, UNIX_EPOCH};

use super::State;

pub(super) fn current_time_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_millis()).ok())
        .unwrap_or(i64::MAX)
}

/// Relative time window selected for the next Feed refresh.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum FeedTimeRange {
    #[default]
    All,
    Day,
    ThreeDays,
    Week,
}

impl FeedTimeRange {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "All time",
            Self::Day => "24h",
            Self::ThreeDays => "3d",
            Self::Week => "7d",
        }
    }

    /// Converts a single refresh time in UTC milliseconds into a wire cutoff.
    pub(crate) fn since_ms(self, now_ms: u64) -> Option<u64> {
        let duration = match self {
            Self::All => return None,
            Self::Day => 86_400_000,
            Self::ThreeDays => 259_200_000,
            Self::Week => 604_800_000,
        };
        Some(now_ms.saturating_sub(duration).max(1))
    }
}

impl State {
    pub(super) fn filter_fixture_time(&self, items: Vec<FeedItem>, now_ms: u64) -> Vec<FeedItem> {
        let Some(since) = self.feed_time_range.since_ms(now_ms) else {
            return items;
        };
        items
            .into_iter()
            .filter(|item| {
                let value = serde_json::Value::String(item.published_at.clone());
                siftivra_contract::normalize_history_since(&value)
                    .and_then(|time| time.as_u64())
                    .is_some_and(|time| time >= since)
            })
            .collect()
    }

    /// Changing the form never starts network work. An in-flight request belongs
    /// to the old selection and must not update the displayed Feed.
    pub(crate) fn select_feed_time_range(&mut self, range: FeedTimeRange) {
        if self.feed_time_range == range {
            return;
        }
        self.clear_feed_new_items();
        self.feed_time_range = range;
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
        if self.crawler_fixture.is_some() && self.status == FeedStatus::CrawlerLoading {
            self.cancel_crawler_refresh();
        }
    }

    pub(crate) fn feed_time_notice(&self) -> Option<String> {
        let selected = self.feed_time_range;
        match self.displayed_feed_time_range {
            Some(displayed) if displayed != selected => Some(format!(
                "Showing {}. Refresh to apply {}.",
                displayed.label(),
                selected.label()
            )),
            None if selected != FeedTimeRange::All => {
                Some(format!("Refresh to load {}.", selected.label()))
            }
            _ => None,
        }
    }
}
