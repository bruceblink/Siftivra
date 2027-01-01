//! Page candidates before expanding evidence. Each overview lane has its own
//! ordering and uses the same page number. Headlines use the separate report page.

use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewedPage {
    pub overview: Overview,
    /// Zero-based page, clamped to the last available page.
    pub page: usize,
    pub pages: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowingPage {
    pub cards: Vec<EventCard>,
    pub page: usize,
    pub pages: usize,
}

#[derive(Clone, Copy)]
struct Candidate<'a> {
    event: &'a Event,
    update: &'a Update,
    reason: SelectionReason,
    unread: bool,
}

impl Snapshot {
    /// Review all matching events in independent lanes. Only the requested
    /// page's cards expand their evidence. The report lane is paged separately.
    pub fn overview_page(
        &self,
        as_of_ms: u64,
        filter: &BriefingFilter,
        page: usize,
        limit: usize,
    ) -> ReviewedPage {
        if limit == 0 {
            return ReviewedPage {
                overview: Overview {
                    changes: Vec::new(),
                    trends: Vec::new(),
                    corrections: Vec::new(),
                    reports: Vec::new(),
                    coverage: self
                        .coverage
                        .iter()
                        .rev()
                        .find(|c| c.observed_ms <= as_of_ms)
                        .cloned(),
                },
                page: 0,
                pages: 1,
            };
        }
        let mut changes = Vec::new();
        let mut trends = Vec::new();
        let mut corrections = Vec::new();
        for event in self.events.values().filter(|e| e.lane != Lane::Report) {
            let current = current_updates(event, as_of_ms);
            let Some(update) = latest(&current) else {
                continue;
            };
            if !filter.matches(event, update) {
                continue;
            }
            if !is_correction(update) {
                let candidate = Candidate {
                    event,
                    update,
                    reason: lane_reason(event.lane),
                    unread: false,
                };
                match event.lane {
                    Lane::Change => changes.push(candidate),
                    Lane::Trend => trends.push(candidate),
                    Lane::Report => unreachable!("reports are paged separately"),
                }
            }
            if let Some(update) = latest_correction(&current) {
                corrections.push(Candidate {
                    event,
                    update,
                    reason: SelectionReason::Correction,
                    unread: false,
                });
            }
        }
        let limit = limit.clamp(1, MAX_CARDS);
        let total = changes.len().max(trends.len()).max(corrections.len());
        let (page, pages) = page_index(total, page, limit);
        let cards = |mut candidates: Vec<Candidate<'_>>| {
            candidates.sort_by(|a, b| {
                (
                    b.event.importance,
                    b.update.occurred_ms,
                    b.update.visible_ms,
                )
                    .cmp(&(
                        a.event.importance,
                        a.update.occurred_ms,
                        a.update.visible_ms,
                    ))
                    .then(a.event.id.cmp(&b.event.id))
            });
            candidates
                .into_iter()
                .skip(page * limit)
                .take(limit)
                .map(|c| self.card(c.event, c.update, c.reason, None, as_of_ms))
                .collect()
        };
        ReviewedPage {
            overview: Overview {
                changes: cards(changes),
                trends: cards(trends),
                corrections: cards(corrections),
                reports: Vec::new(),
                coverage: self
                    .coverage
                    .iter()
                    .rev()
                    .find(|c| c.observed_ms <= as_of_ms)
                    .cloned(),
            },
            page,
            pages,
        }
    }

    /// Following has its own ordering and page count. Paused follows remain
    /// reachable. Turning personalization off returns an empty page.
    pub fn following_page(
        &self,
        reader: &Reader,
        as_of_ms: u64,
        filter: &BriefingFilter,
        page: usize,
        limit: usize,
    ) -> FollowingPage {
        if limit == 0 {
            return FollowingPage {
                cards: Vec::new(),
                page: 0,
                pages: 1,
            };
        }
        let mut candidates = Vec::new();
        if reader.enabled() {
            for event in self
                .events
                .values()
                .filter(|e| self.effective_follow(e, reader).is_some())
            {
                let current = current_updates(event, as_of_ms);
                let Some(latest_update) = latest(&current) else {
                    continue;
                };
                if !filter.matches(event, latest_update) {
                    continue;
                }
                // A correction can arrive after a later event in the timeline.
                // Surface its exact unseen version until the reader reviews it.
                let update = if self.effective_follow(event, reader) == Some(FollowState::Active) {
                    current
                        .iter()
                        .copied()
                        .filter(|u| is_correction(u) && !reader.seen(&update_key(event.id, u)))
                        .max_by_key(|u| (u.visible_ms, u.occurred_ms, u.node, u.version))
                        .unwrap_or(latest_update)
                } else {
                    latest_update
                };
                let reason = if is_correction(update) {
                    SelectionReason::Correction
                } else {
                    lane_reason(event.lane)
                };
                let unread = self.effective_follow(event, reader) == Some(FollowState::Active)
                    && current
                        .iter()
                        .any(|u| !reader.seen(&update_key(event.id, u)));
                candidates.push(Candidate {
                    event,
                    update,
                    reason,
                    unread,
                });
            }
        }
        candidates.sort_by(|a, b| {
            (
                b.unread,
                b.reason == SelectionReason::Correction,
                b.event.importance,
                b.update.visible_ms,
            )
                .cmp(&(
                    a.unread,
                    a.reason == SelectionReason::Correction,
                    a.event.importance,
                    a.update.visible_ms,
                ))
                .then(a.event.id.cmp(&b.event.id))
        });
        let limit = limit.clamp(1, MAX_CARDS);
        let (page, pages) = page_index(candidates.len(), page, limit);
        let cards = candidates
            .into_iter()
            .skip(page * limit)
            .take(limit)
            .map(|c| self.card(c.event, c.update, c.reason, Some(reader), as_of_ms))
            .collect();
        FollowingPage { cards, page, pages }
    }
}

fn page_index(total: usize, requested: usize, limit: usize) -> (usize, usize) {
    let pages = total.div_ceil(limit).max(1);
    (requested.min(pages - 1), pages)
}
