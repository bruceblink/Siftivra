use super::*;
use crate::evidence::{Citation, Claim, Evidence, Origin, Record};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type CitationKey = (String, u32, u32);

pub(super) fn citation_key(c: &Citation) -> CitationKey {
    (c.url.as_str().to_owned(), c.version, c.passage)
}

/// A fully validated snapshot. Nothing is fetched or persisted here.
pub struct Snapshot {
    pub(super) events: BTreeMap<u64, Event>,
    pub(super) evidence: Evidence,
    pub(super) sources: BTreeMap<CitationKey, SourceText>,
    pub(super) coverage: Vec<Coverage>,
}

impl Snapshot {
    /// Reject the entire import on invalid identities, references, or bounds.
    /// The caller is responsible for authorization and reviewed event identity.
    pub fn new(
        events: Vec<Event>,
        records: Vec<Record>,
        sources: Vec<SourceText>,
        mut coverage: Vec<Coverage>,
    ) -> Result<Self, Error> {
        if events.len() > MAX_EVENTS
            || records.len() > crate::evidence::MAX_RECORDS
            || sources.len() > MAX_SOURCES
            || coverage.len() > MAX_UPDATES
        {
            return Err(Error::TooMany);
        }
        let sources = source_index(sources)?;
        validate_expansion(&events, &records, &sources)?;
        let mut first_claim = BTreeMap::<Claim, u64>::new();
        let mut primary = BTreeMap::<(Claim, CitationKey), u64>::new();
        for record in &records {
            require_source(&sources, &record.citation, record.observed_ms)?;
            first_claim
                .entry(record.claim)
                .and_modify(|t| *t = (*t).min(record.observed_ms))
                .or_insert(record.observed_ms);
            if matches!(record.origin, Origin::Primary { .. }) {
                primary
                    .entry((record.claim, citation_key(&record.citation)))
                    .and_modify(|t| *t = (*t).min(record.observed_ms))
                    .or_insert(record.observed_ms);
            }
        }
        let mut claims = BTreeMap::<Claim, u64>::new();
        for ((claim, _), time) in primary {
            claims
                .entry(claim)
                .and_modify(|t| *t = (*t).max(time))
                .or_insert(time);
        }
        let evidence = Evidence::new(records).map_err(Error::Evidence)?;
        let events = event_index(events, &sources, &first_claim, &claims)?;
        coverage.sort_by_key(|c| c.observed_ms);
        for c in &coverage {
            validate_coverage(c)?;
        }
        for pair in coverage.windows(2) {
            if pair[0].observed_ms == pair[1].observed_ms && pair[0] != pair[1] {
                return Err(Error::Conflict);
            }
        }
        coverage.dedup();
        Ok(Self {
            events,
            evidence,
            sources,
            coverage,
        })
    }

    /// Reject reused update identities across two snapshots of the same dataset.
    /// Missing updates and new versions are allowed. This compares only the
    /// overlapping update records; the caller must establish the dataset scope.
    pub fn validate_update_versions(&self, next: &Self) -> Result<(), Error> {
        for (id, event) in &next.events {
            let Some(previous) = self.events.get(id) else {
                continue;
            };
            for update in &event.updates {
                if let Ok(index) = previous
                    .updates
                    .binary_search_by_key(&(update.node, update.version), |u| (u.node, u.version))
                    && previous.updates[index] != *update
                {
                    return Err(Error::Conflict);
                }
            }
        }
        Ok(())
    }

    /// Source lookups honor the same discovery cutoff as the briefing.
    pub fn source(&self, citation: &Citation, as_of_ms: u64) -> Option<&SourceText> {
        self.sources
            .get(&citation_key(citation))
            .filter(|s| s.visible_ms <= as_of_ms)
    }

    /// Only an explicit action on a visible version records it as seen.
    pub fn mark_seen(&self, reader: &mut Reader, key: UpdateKey, as_of_ms: u64) -> bool {
        let exists = self.events.get(&key.event).is_some_and(|event| {
            event
                .updates
                .iter()
                .any(|u| u.node == key.node && u.version == key.version && u.visible_ms <= as_of_ms)
        });
        exists && reader.insert_seen(key)
    }
}

/// An update can expose all citations of its claim. Bound the total expanded
/// output before constructing views, including repeated links and text.
fn validate_expansion(
    events: &[Event],
    records: &[Record],
    sources: &BTreeMap<CitationKey, SourceText>,
) -> Result<(), Error> {
    let mut unique = BTreeSet::new();
    let mut costs = BTreeMap::<Claim, (usize, usize)>::new();
    for record in records {
        let key = citation_key(&record.citation);
        if unique.insert((record.claim, key)) {
            let cost = source_cost(sources, &record.citation)?;
            let entry = costs.entry(record.claim).or_default();
            entry.0 = entry.0.saturating_add(1);
            entry.1 = entry.1.saturating_add(cost);
        }
    }
    let mut count = 0usize;
    let mut bytes = 0usize;
    for update in events.iter().flat_map(|event| &event.updates) {
        if let Some((n, size)) = update.claim.and_then(|claim| costs.get(&claim)) {
            count = count.saturating_add(*n);
            bytes = bytes.saturating_add(*size);
        }
        for link in &update.links {
            count = count.saturating_add(1);
            bytes = bytes.saturating_add(source_cost(sources, &link.citation)?);
        }
        if count > MAX_SOURCES || bytes > MAX_EXPANDED_EVIDENCE_BYTES {
            return Err(Error::TooMany);
        }
    }
    for point in events
        .iter()
        .flat_map(|e| &e.series)
        .flat_map(|s| &s.points)
    {
        count = count.saturating_add(1);
        bytes = bytes.saturating_add(source_cost(sources, &point.citation)?);
        if count > MAX_SOURCES || bytes > MAX_EXPANDED_EVIDENCE_BYTES {
            return Err(Error::TooMany);
        }
    }
    Ok(())
}

fn source_cost(
    sources: &BTreeMap<CitationKey, SourceText>,
    citation: &Citation,
) -> Result<usize, Error> {
    let source = sources.get(&citation_key(citation)).ok_or(Error::Invalid)?;
    Ok(source
        .source
        .len()
        .saturating_add(source.excerpt.len())
        .saturating_add(citation.url.as_str().len()))
}

fn valid_text(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= MAX_TEXT_BYTES
}

fn source_index(sources: Vec<SourceText>) -> Result<BTreeMap<CitationKey, SourceText>, Error> {
    let mut result = BTreeMap::new();
    for source in sources {
        if source.citation.version == 0
            || source.citation.passage == 0
            || !valid_text(&source.source)
            || match source.content_kind {
                SourceContentKind::Restricted => !source.excerpt.is_empty(),
                _ => !valid_text(&source.excerpt),
            }
        {
            return Err(Error::Invalid);
        }
        let key = citation_key(&source.citation);
        if let Some(previous) = result.insert(key, source.clone())
            && previous != source
        {
            return Err(Error::Conflict);
        }
    }
    Ok(result)
}

fn require_source(
    sources: &BTreeMap<CitationKey, SourceText>,
    citation: &Citation,
    visible_ms: u64,
) -> Result<(), Error> {
    if sources
        .get(&citation_key(citation))
        .is_some_and(|source| source.visible_ms <= visible_ms)
    {
        Ok(())
    } else {
        Err(Error::Invalid)
    }
}

fn event_index(
    events: Vec<Event>,
    sources: &BTreeMap<CitationKey, SourceText>,
    first_claim: &BTreeMap<Claim, u64>,
    claims: &BTreeMap<Claim, u64>,
) -> Result<BTreeMap<u64, Event>, Error> {
    let mut result = BTreeMap::new();
    let mut updates = 0usize;
    let mut points = 0usize;
    let mut series = 0usize;
    let mut links = 0usize;
    let mut claim_updates = BTreeMap::<Claim, u64>::new();
    for mut event in events {
        updates = updates.saturating_add(event.updates.len());
        series = series.saturating_add(event.series.len());
        for s in &event.series {
            points = points.saturating_add(s.points.len());
        }
        for update in &event.updates {
            links = links.saturating_add(update.links.len());
        }
        if updates > MAX_UPDATES
            || points > MAX_SERIES_POINTS
            || series > MAX_EVENTS
            || links > MAX_SOURCES
        {
            return Err(Error::TooMany);
        }
        if event.id == 0
            || !valid_text(&event.title)
            || !valid_text(&event.region)
            || !valid_text(&event.topic)
            || event.updates.is_empty()
        {
            return Err(Error::Invalid);
        }
        let report = event.lane == Lane::Report;
        if (report
            && (event.importance != 0 || !event.series.is_empty() || event.updates.len() != 1))
            || event.updates.iter().any(|u| {
                matches!(u.kind, UpdateKind::Headline { .. }) != report
                    || (report
                        && (u.claim.is_some()
                            || u.links.iter().any(|l| l.role != EvidenceRole::Context)))
            })
        {
            return Err(Error::Invalid);
        }
        validate_updates(&mut event.updates, sources, first_claim, &mut claim_updates)?;
        validate_series(&mut event.series, sources)?;
        let update_times: BTreeSet<_> = event.updates.iter().map(|u| u.visible_ms).collect();
        if event
            .series
            .iter()
            .flat_map(|s| &s.points)
            .any(|p| !update_times.contains(&p.visible_ms))
        {
            return Err(Error::Invalid);
        }
        if result.insert(event.id, event).is_some() {
            return Err(Error::Conflict);
        }
    }
    // New primary evidence must be represented by an explicit update version.
    // Otherwise a previously seen card could silently acquire a changed value.
    if claims
        .iter()
        .any(|(claim, time)| claim_updates.get(claim).is_none_or(|t| t < time))
    {
        return Err(Error::Invalid);
    }
    Ok(result)
}

fn validate_updates(
    updates: &mut [Update],
    sources: &BTreeMap<CitationKey, SourceText>,
    claims: &BTreeMap<Claim, u64>,
    claim_updates: &mut BTreeMap<Claim, u64>,
) -> Result<(), Error> {
    updates.sort_by_key(|u| (u.node, u.version));
    let mut keys = BTreeSet::new();
    for update in updates {
        if update.node == 0
            || update.version == 0
            || update.occurred_ms > update.visible_ms
            || !valid_text(&update.text)
            || !valid_text(&update.limitation)
            || (update.links.is_empty() && update.claim.is_none())
        {
            return Err(Error::Invalid);
        }
        if !keys.insert((update.node, update.version)) {
            return Err(Error::Conflict);
        }
        let mut links = BTreeSet::new();
        for link in &update.links {
            if !matches!(
                link.role,
                EvidenceRole::Supports | EvidenceRole::Contradicts | EvidenceRole::Context
            ) || !links.insert(citation_key(&link.citation))
            {
                return Err(Error::Invalid);
            }
            require_source(sources, &link.citation, update.visible_ms)?;
        }
        if let Some(claim) = update.claim {
            if claims.get(&claim).is_none_or(|t| *t > update.visible_ms) {
                return Err(Error::Invalid);
            }
            claim_updates
                .entry(claim)
                .and_modify(|t| *t = (*t).max(update.visible_ms))
                .or_insert(update.visible_ms);
        }
    }
    Ok(())
}

fn validate_series(
    series: &mut [Series],
    sources: &BTreeMap<CitationKey, SourceText>,
) -> Result<(), Error> {
    series.sort_by_key(|s| s.id);
    let mut ids = BTreeSet::new();
    for s in series {
        if s.id == 0 || !ids.insert(s.id) {
            return Err(Error::Conflict);
        }
        if [&s.label, &s.unit, &s.definition, &s.region]
            .iter()
            .any(|v| !valid_text(v))
        {
            return Err(Error::Invalid);
        }
        s.points.sort_by_key(|p| (p.at_ms, p.revision));
        let mut keys = BTreeSet::new();
        for p in &s.points {
            if p.revision == 0
                || p.at_ms > p.visible_ms
                || p.denominator == Some(0)
                || (p.numerator.is_none() && p.denominator.is_some())
                || matches!((p.numerator, p.denominator), (Some(n), Some(d)) if n > d)
            {
                return Err(Error::Invalid);
            }
            if !keys.insert((p.at_ms, p.revision)) {
                return Err(Error::Conflict);
            }
            require_source(sources, &p.citation, p.visible_ms)?;
        }
    }
    Ok(())
}

fn validate_coverage(c: &Coverage) -> Result<(), Error> {
    let accounted =
        u64::from(c.sources_succeeded) + u64::from(c.sources_failed) + u64::from(c.sources_denied);
    if !valid_text(&c.scope)
        || accounted > u64::from(c.sources_total)
        || c.last_success_ms.is_some_and(|t| t > c.observed_ms)
        || c.period_start_ms.is_some_and(|t| t > c.observed_ms)
        || c.period_end_ms.is_some_and(|t| t > c.observed_ms)
        || matches!((c.period_start_ms, c.period_end_ms), (Some(a), Some(b)) if a > b)
        || (c.state == CoverageState::Fresh
            && (c.sources_total == 0 || c.sources_succeeded != c.sources_total))
        || (c.state == CoverageState::Partial
            && (c.sources_succeeded == 0 || c.sources_succeeded == c.sources_total))
        || (c.state == CoverageState::Permission && c.sources_denied == 0)
    {
        return Err(Error::Invalid);
    }
    Ok(())
}
