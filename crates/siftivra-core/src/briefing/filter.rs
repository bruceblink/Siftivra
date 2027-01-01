use super::{Event, Lane, Reader, Snapshot, Update, current_updates, latest};
use std::collections::BTreeSet;

/// Explicit filters for reviewed events. Time is inclusive and applies to the
/// latest visible update's occurrence, not the report's publication date.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BriefingFilter {
    pub since_ms: Option<u64>,
    pub region: Option<String>,
    pub topic: Option<String>,
}

impl BriefingFilter {
    pub fn is_empty(&self) -> bool {
        self.since_ms.is_none() && self.region.is_none() && self.topic.is_none()
    }

    pub(super) fn matches(&self, event: &Event, update: &Update) -> bool {
        self.since_ms.is_none_or(|t| update.occurred_ms >= t)
            && self.region.as_ref().is_none_or(|r| *r == event.region)
            && self.topic.as_ref().is_none_or(|t| *t == event.topic)
            && (event.lane != Lane::Report || self.is_empty())
    }
}

/// Options describe only reviewed events visible at the requested cutoff.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FilterOptions {
    pub regions: Vec<String>,
    pub topics: Vec<String>,
    pub earliest_ms: Option<u64>,
}

impl Snapshot {
    pub fn overview_options(&self, as_of_ms: u64) -> FilterOptions {
        options(self.events.values(), as_of_ms)
    }

    pub fn following_options(&self, reader: &Reader, as_of_ms: u64) -> FilterOptions {
        if !reader.enabled() {
            return FilterOptions::default();
        }
        options(
            self.events
                .values()
                .filter(|e| self.effective_follow(e, reader).is_some()),
            as_of_ms,
        )
    }
}

fn options<'a>(events: impl Iterator<Item = &'a Event>, as_of_ms: u64) -> FilterOptions {
    let mut regions = BTreeSet::new();
    let mut topics = BTreeSet::new();
    let mut earliest = None;
    for event in events.filter(|e| e.lane != Lane::Report) {
        let updates = current_updates(event, as_of_ms);
        if latest(&updates).is_none() {
            continue;
        }
        regions.insert(event.region.clone());
        topics.insert(event.topic.clone());
        for update in updates {
            earliest =
                Some(earliest.map_or(update.occurred_ms, |t: u64| t.min(update.occurred_ms)));
        }
    }
    FilterOptions {
        regions: regions.into_iter().collect(),
        topics: topics.into_iter().collect(),
        earliest_ms: earliest,
    }
}
