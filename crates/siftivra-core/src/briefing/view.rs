use super::*;
use crate::evidence::{Citation, Estimate, Measure, Origin};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionReason {
    ImportantChange,
    SlowTrend,
    Correction,
    FeedReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstimateView {
    NoClaim,
    Unknown,
    Disputed,
    Reported(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvidenceItem {
    pub citation: Citation,
    pub source: String,
    pub excerpt: String,
    pub role: EvidenceRole,
    pub measure: Option<Measure>,
    pub value: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateView {
    pub key: UpdateKey,
    pub occurred_ms: u64,
    pub visible_ms: u64,
    pub kind: UpdateKind,
    pub text: String,
    pub limitation: String,
    pub seen: bool,
    pub evidence: Vec<EvidenceItem>,
    pub estimate: EstimateView,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MetricValue {
    pub numerator: u64,
    pub denominator: Option<u64>,
    pub unit: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PointView {
    pub at_ms: u64,
    pub visible_ms: u64,
    pub revision: u32,
    pub value: Option<MetricValue>,
    pub evidence: EvidenceItem,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeriesView {
    pub id: u64,
    pub label: String,
    pub unit: String,
    pub definition: String,
    pub region: String,
    /// One latest visible revision per explicitly supplied period. No
    /// interpolation, zero filling, or conversion between definitions.
    pub points: Vec<PointView>,
    /// Earlier revisions remain available for source review.
    pub history: Vec<PointView>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventCard {
    pub id: u64,
    pub title: String,
    pub region: String,
    pub topic: String,
    pub lane: Lane,
    pub reason: SelectionReason,
    pub update: UpdateView,
    pub comparison: Option<MetricValue>,
    pub unseen: usize,
    pub follow_state: Option<FollowState>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    pub changes: Vec<EventCard>,
    pub trends: Vec<EventCard>,
    pub corrections: Vec<EventCard>,
    pub reports: Vec<EventCard>,
    pub coverage: Option<Coverage>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportPage {
    pub cards: Vec<EventCard>,
    pub total: usize,
    pub offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventDetail {
    pub card: EventCard,
    pub timeline: Vec<UpdateView>,
    pub series: Vec<SeriesView>,
}

impl Snapshot {
    /// Public ranking has no reader argument. Corrections remain available even
    /// when personalization is disabled. The limit applies to each lane.
    pub fn overview(&self, as_of_ms: u64, limit: usize) -> Overview {
        self.overview_filtered(as_of_ms, limit, &BriefingFilter::default())
    }

    /// Filters apply to reviewed events. Feed headlines have no event region
    /// or occurrence and remain available through report_page instead.
    pub fn overview_filtered(
        &self,
        as_of_ms: u64,
        limit: usize,
        filter: &BriefingFilter,
    ) -> Overview {
        let limit = limit.min(MAX_CARDS);
        let mut changes = Vec::new();
        let mut trends = Vec::new();
        let mut corrections = Vec::new();
        for event in self.events.values() {
            if event.lane == Lane::Report {
                continue;
            }
            let current = current_updates(event, as_of_ms);
            if let Some(latest) = latest(&current) {
                if !filter.matches(event, latest) {
                    continue;
                }
                if !is_correction(latest) {
                    let reason = lane_reason(event.lane);
                    let card = self.card(event, latest, reason, None, as_of_ms);
                    match event.lane {
                        Lane::Change => changes.push((event.importance, card)),
                        Lane::Trend => trends.push((event.importance, card)),
                        Lane::Report => unreachable!("reports are paged separately"),
                    }
                }
                if let Some(correction) = latest_correction(&current) {
                    let card = self.card(
                        event,
                        correction,
                        SelectionReason::Correction,
                        None,
                        as_of_ms,
                    );
                    corrections.push((event.importance, card));
                }
            }
        }
        Overview {
            changes: ranked(changes, limit),
            trends: ranked(trends, limit),
            corrections: ranked(corrections, limit),
            reports: if filter.is_empty() {
                self.report_page(as_of_ms, 0, limit).cards
            } else {
                Vec::new()
            },
            coverage: self
                .coverage
                .iter()
                .rev()
                .find(|c| c.observed_ms <= as_of_ms)
                .cloned(),
        }
    }

    /// All loaded headlines are reachable without promoting them to events.
    /// Ordering uses the supplied publication date, then discovery and ID.
    pub fn report_page(&self, as_of_ms: u64, offset: usize, limit: usize) -> ReportPage {
        let mut reports: Vec<_> = self
            .events
            .values()
            .filter(|e| e.lane == Lane::Report)
            .filter_map(|e| latest(&current_updates(e, as_of_ms)).map(|u| (e, u)))
            .collect();
        let publication = |u: &Update| match u.kind {
            UpdateKind::Headline { published_ms } => published_ms,
            _ => None,
        };
        reports.sort_by(|(a, au), (b, bu)| {
            publication(bu)
                .cmp(&publication(au))
                .then(bu.visible_ms.cmp(&au.visible_ms))
                .then(a.id.cmp(&b.id))
        });
        let total = reports.len();
        let offset = offset.min(total);
        let cards = reports
            .into_iter()
            .skip(offset)
            .take(limit.min(MAX_CARDS))
            .map(|(e, u)| self.card(e, u, SelectionReason::FeedReport, None, as_of_ms))
            .collect();
        ReportPage {
            cards,
            total,
            offset,
        }
    }

    /// Paused follows remain available for review and resumption, but do not
    /// count as unread reminders. Disabling personalization hides this list.
    pub fn following(&self, reader: &Reader, as_of_ms: u64, limit: usize) -> Vec<EventCard> {
        self.following_filtered(reader, as_of_ms, limit, &BriefingFilter::default())
    }

    pub fn following_filtered(
        &self,
        reader: &Reader,
        as_of_ms: u64,
        limit: usize,
        filter: &BriefingFilter,
    ) -> Vec<EventCard> {
        if !reader.enabled() {
            return Vec::new();
        }
        let mut cards = Vec::new();
        for event in self
            .events
            .values()
            .filter(|e| reader.follow_state(e.id).is_some())
        {
            let current = current_updates(event, as_of_ms);
            if let Some(update) = latest(&current) {
                if !filter.matches(event, update) {
                    continue;
                }
                let reason = if is_correction(update) {
                    SelectionReason::Correction
                } else {
                    lane_reason(event.lane)
                };
                let card = self.card(event, update, reason, Some(reader), as_of_ms);
                cards.push((event.importance, card));
            }
        }
        cards.sort_by(|(ai, a), (bi, b)| {
            (
                b.unseen > 0,
                b.reason == SelectionReason::Correction,
                bi,
                b.update.visible_ms,
            )
                .cmp(&(
                    a.unseen > 0,
                    a.reason == SelectionReason::Correction,
                    ai,
                    a.update.visible_ms,
                ))
                .then(a.id.cmp(&b.id))
        });
        cards
            .into_iter()
            .take(limit.min(MAX_CARDS))
            .map(|(_, card)| card)
            .collect()
    }

    /// Viewing a detail is read-only. Only mark_seen changes reader state.
    pub fn detail(&self, id: u64, reader: &Reader, as_of_ms: u64) -> Option<EventDetail> {
        let event = self.events.get(&id)?;
        let current = current_updates(event, as_of_ms);
        let update = latest(&current)?;
        let reason = if is_correction(update) {
            SelectionReason::Correction
        } else {
            lane_reason(event.lane)
        };
        let card = self.card(event, update, reason, Some(reader), as_of_ms);
        let mut timeline: Vec<_> = event
            .updates
            .iter()
            .filter(|u| u.visible_ms <= as_of_ms)
            .map(|u| self.update_view(id, u, Some(reader), as_of_ms))
            .collect();
        timeline.sort_by_key(|u| (u.occurred_ms, u.visible_ms, u.key.node, u.key.version));
        Some(EventDetail {
            card,
            timeline,
            series: self.series_views(event, as_of_ms),
        })
    }

    fn card(
        &self,
        event: &Event,
        update: &Update,
        reason: SelectionReason,
        reader: Option<&Reader>,
        as_of_ms: u64,
    ) -> EventCard {
        let follow_state = reader.and_then(|r| r.follow_state(event.id));
        let unseen = if follow_state == Some(FollowState::Active) {
            current_updates(event, as_of_ms)
                .iter()
                .filter(|u| {
                    let key = update_key(event.id, u);
                    reader.is_some_and(|r| !r.seen(&key))
                })
                .count()
        } else {
            0
        };
        let comparison = latest_comparison(event, as_of_ms);
        EventCard {
            id: event.id,
            title: event.title.clone(),
            region: event.region.clone(),
            topic: event.topic.clone(),
            lane: event.lane,
            reason,
            update: self.update_view(event.id, update, reader, as_of_ms),
            comparison,
            unseen,
            follow_state,
        }
    }

    fn update_view(
        &self,
        event: u64,
        update: &Update,
        reader: Option<&Reader>,
        as_of_ms: u64,
    ) -> UpdateView {
        let key = update_key(event, update);
        let mut evidence = Vec::new();
        let mut estimate = EstimateView::NoClaim;
        if let Some(claim) = update.claim {
            let view = self.evidence.view(claim, update.visible_ms);
            estimate = match view.estimate() {
                Estimate::Unknown => EstimateView::Unknown,
                Estimate::Disputed => EstimateView::Disputed,
                Estimate::Reported(n) => EstimateView::Reported(n),
            };
            let mut revisions = BTreeMap::new();
            for record in &view.records {
                if let Origin::Primary { series, revision } = record.origin {
                    revisions
                        .entry(series)
                        .and_modify(|r: &mut u32| *r = (*r).max(revision))
                        .or_insert(revision);
                }
            }
            // Copies can arrive later without creating a new update. They
            // remain traceable but never count as independent support.
            let all = self.evidence.view(claim, as_of_ms);
            for record in all.records {
                let role = match record.origin {
                    Origin::Copy(_) => EvidenceRole::Copy,
                    Origin::Unknown => EvidenceRole::Unknown,
                    Origin::Primary { series, revision } => {
                        if record.observed_ms > update.visible_ms {
                            continue;
                        }
                        if revisions.get(&series) != Some(&revision) {
                            EvidenceRole::Historical
                        } else if record.value.is_none() {
                            EvidenceRole::Withdrawn
                        } else {
                            update
                                .links
                                .iter()
                                .find(|l| l.citation == record.citation)
                                .map_or(
                                    if estimate == EstimateView::Disputed {
                                        EvidenceRole::Context
                                    } else {
                                        EvidenceRole::Supports
                                    },
                                    |l| l.role,
                                )
                        }
                    }
                };
                self.push_evidence(&mut evidence, &record.citation, role, as_of_ms);
                if let Some(item) = evidence
                    .last_mut()
                    .filter(|e| e.citation == record.citation)
                {
                    item.measure = Some(record.claim.measure);
                    item.value = record.value;
                }
            }
        }
        for link in &update.links {
            self.push_evidence(&mut evidence, &link.citation, link.role, update.visible_ms);
        }
        UpdateView {
            key,
            occurred_ms: update.occurred_ms,
            visible_ms: update.visible_ms,
            kind: update.kind,
            text: update.text.clone(),
            limitation: update.limitation.clone(),
            seen: reader.is_some_and(|r| r.seen(&key)),
            evidence,
            estimate,
        }
    }

    fn push_evidence(
        &self,
        output: &mut Vec<EvidenceItem>,
        citation: &Citation,
        role: EvidenceRole,
        as_of_ms: u64,
    ) {
        if output.iter().any(|e| e.citation == *citation) {
            return;
        }
        if let Some(source) = self.source(citation, as_of_ms) {
            output.push(EvidenceItem {
                citation: citation.clone(),
                source: source.source.clone(),
                excerpt: source.excerpt.clone(),
                role,
                measure: None,
                value: None,
            });
        }
    }

    fn series_views(&self, event: &Event, as_of_ms: u64) -> Vec<SeriesView> {
        event
            .series
            .iter()
            .filter_map(|series| {
                let mut latest = BTreeMap::new();
                for point in series.points.iter().filter(|p| p.visible_ms <= as_of_ms) {
                    let slot = latest.entry(point.at_ms).or_insert(point);
                    if point.revision > slot.revision {
                        *slot = point;
                    }
                }
                let history: Vec<_> = series
                    .points
                    .iter()
                    .filter(|p| {
                        p.visible_ms <= as_of_ms
                            && latest
                                .get(&p.at_ms)
                                .is_some_and(|q| q.revision != p.revision)
                    })
                    .filter_map(|p| self.point_view(series, p, as_of_ms, true))
                    .collect();
                let points: Vec<_> = latest
                    .into_values()
                    .filter_map(|point| self.point_view(series, point, as_of_ms, false))
                    .collect();
                if points.is_empty() {
                    return None;
                }
                Some(SeriesView {
                    id: series.id,
                    label: series.label.clone(),
                    unit: series.unit.clone(),
                    definition: series.definition.clone(),
                    region: series.region.clone(),
                    points,
                    history,
                })
            })
            .collect()
    }

    fn point_view(
        &self,
        series: &Series,
        point: &SeriesPoint,
        as_of_ms: u64,
        historical: bool,
    ) -> Option<PointView> {
        let mut citations = Vec::new();
        let role = if historical {
            EvidenceRole::Historical
        } else if point.numerator.is_none() && point.revision > 1 {
            EvidenceRole::Withdrawn
        } else {
            EvidenceRole::Context
        };
        self.push_evidence(&mut citations, &point.citation, role, as_of_ms);
        Some(PointView {
            at_ms: point.at_ms,
            visible_ms: point.visible_ms,
            revision: point.revision,
            value: point.numerator.map(|n| MetricValue {
                numerator: n,
                denominator: point.denominator,
                unit: series.unit.clone(),
            }),
            evidence: citations.pop()?,
        })
    }
}

fn update_key(event: u64, update: &Update) -> UpdateKey {
    UpdateKey {
        event,
        node: update.node,
        version: update.version,
    }
}

fn latest_comparison(event: &Event, as_of_ms: u64) -> Option<MetricValue> {
    let (series, point) = event.series.iter().find_map(|s| {
        s.points
            .iter()
            .filter(|p| p.visible_ms <= as_of_ms)
            .max_by_key(|p| (p.at_ms, p.revision))
            .map(|p| (s, p))
    })?;
    point.numerator.map(|numerator| MetricValue {
        numerator,
        denominator: point.denominator,
        unit: series.unit.clone(),
    })
}

pub(super) fn current_updates(event: &Event, as_of_ms: u64) -> Vec<&Update> {
    let mut nodes = BTreeMap::<u64, &Update>::new();
    for update in event.updates.iter().filter(|u| u.visible_ms <= as_of_ms) {
        let slot = nodes.entry(update.node).or_insert(update);
        if update.version > slot.version {
            *slot = update;
        }
    }
    nodes.into_values().collect()
}

pub(super) fn latest<'a>(updates: &[&'a Update]) -> Option<&'a Update> {
    updates
        .iter()
        .copied()
        .max_by_key(|u| (u.occurred_ms, u.visible_ms, u.node, u.version))
}

fn is_correction(update: &Update) -> bool {
    matches!(update.kind, UpdateKind::Correction | UpdateKind::Withdrawal)
}

fn latest_correction<'a>(updates: &[&'a Update]) -> Option<&'a Update> {
    updates
        .iter()
        .copied()
        .filter(|u| is_correction(u))
        .max_by_key(|u| (u.visible_ms, u.occurred_ms, u.node, u.version))
}

fn lane_reason(lane: Lane) -> SelectionReason {
    match lane {
        Lane::Change => SelectionReason::ImportantChange,
        Lane::Trend => SelectionReason::SlowTrend,
        Lane::Report => SelectionReason::FeedReport,
    }
}

fn ranked(mut cards: Vec<(u8, EventCard)>, limit: usize) -> Vec<EventCard> {
    cards.sort_by(|(ai, a), (bi, b)| {
        (bi, b.update.occurred_ms, b.update.visible_ms)
            .cmp(&(ai, a.update.occurred_ms, a.update.visible_ms))
            .then(a.id.cmp(&b.id))
    });
    cards
        .into_iter()
        .take(limit)
        .map(|(_, card)| card)
        .collect()
}
