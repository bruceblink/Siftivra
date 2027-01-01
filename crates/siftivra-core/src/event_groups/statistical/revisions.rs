//! Opt-in revision links over reviewer-checked official statistical evidence.
//!
//! The caller supplies authorized, separately captured table or chart excerpts.
//! An anchor identifies the original publication passage, while the evidence
//! identifies the saved section and its first availability. Neither establishes
//! independent evidence or validates a claim automatically. No grouping or
//! reading state is modified.
use super::{Issuer, Language, publication};
use crate::event_groups::{Error, Grouping, PassageId, RelationError, relations::membership};
use crate::local_filter::MAX_PASSAGES;
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, Month};

/// Each series has one fixed unit and issuer. Canada uses persons and Eurostat
/// uses tenths of a percent, with no conversion between series.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Series {
    CanadaEmploymentMonthlyChange,
    EuroAreaRealGdpQuarterlyChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Estimate,
    Revision {
        previous: i32,
    },
    /// A comparison with a previously reported period, without a revision.
    Restatement,
}

/// The full saved UTF-8 excerpt has an implied byte range of [0, len). The
/// caller must check the official table field when normalizing its value.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Evidence {
    pub section: String,
    pub excerpt: String,
    pub first_seen_ms: u64,
}

/// One reviewed value for a normalized period. A publication may carry values
/// for several periods, each with its own kind and evidence.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Measurement {
    pub anchor: PassageId,
    pub series: Series,
    pub period: Date,
    pub value: i32,
    pub kind: Kind,
    pub evidence: Evidence,
}

/// A proposal from the new publication to its immediately preceding eligible
/// publication. Evidence belongs to the corresponding endpoint. Availability
/// includes both anchors and both saved excerpts.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Link {
    pub from: PassageId,
    pub to: PassageId,
    pub from_evidence: Evidence,
    pub to_evidence: Evidence,
    pub series: Series,
    pub period: Date,
    pub value: i32,
    pub previous: i32,
    pub available_ms: u64,
}

impl Series {
    fn issuer(self) -> Issuer {
        match self {
            Self::CanadaEmploymentMonthlyChange => Issuer::StatisticsCanada,
            Self::EuroAreaRealGdpQuarterlyChange => Issuer::Eurostat,
        }
    }

    fn valid_period(self, period: Date) -> bool {
        period.day() == 1
            && (self != Self::EuroAreaRealGdpQuarterlyChange
                || matches!(
                    period.month(),
                    Month::January | Month::April | Month::July | Month::October
                ))
    }
}

/// Replay only visible measurements. Unknown anchors may belong to future
/// observations and are ignored. A visible, known measurement with malformed
/// evidence or period is invalid. Different publications on the same day,
/// conflicting versions, or inconsistent groups block a link through that day.
/// A later-discovered predecessor can support a link once both endpoints and
/// their evidence are visible. Exact duplicate inputs are idempotent.
pub fn replay(grouping: &Grouping, measurements: &[Measurement]) -> Result<Vec<Link>, Error> {
    if measurements.len() > MAX_PASSAGES {
        return Err(Error::TooMany);
    }
    let locations = membership(grouping).map_err(|error| match error {
        RelationError::TooMany => Error::TooMany,
        _ => Error::Invalid,
    })?;
    let mut origins = BTreeMap::<_, BTreeSet<_>>::new();
    for id in grouping.first_seen.keys() {
        origins
            .entry(id.url.as_str())
            .or_default()
            .insert((id.source, id.version));
    }
    let buckets = collect(grouping, measurements, &locations)?;
    let mut links = Vec::new();
    for days in buckets.values() {
        let mut previous = None;
        for publications in days.values() {
            let current = if publications.len() == 1 {
                candidate(
                    publications.values().next().expect("one publication"),
                    &locations,
                    grouping,
                    &origins,
                )
            } else {
                None
            };
            if let (Some(prior), Some(next)) = (previous, current.as_ref()) {
                add_link(prior, next, &locations, grouping, &mut links);
            }
            previous = current;
        }
    }
    links.sort();
    Ok(links)
}

type Days<'a> = BTreeMap<Date, BTreeMap<String, Vec<&'a Measurement>>>;
type Buckets<'a> = BTreeMap<(u32, Series, Date), Days<'a>>;

/// Official dates come from the validated publication identifiers, never
/// from observation clocks. Keep competing values in the same bucket so they
/// cannot disappear and allow a shortcut.
fn collect<'a>(
    grouping: &Grouping,
    measurements: &'a [Measurement],
    locations: &BTreeMap<&PassageId, usize>,
) -> Result<Buckets<'a>, Error> {
    let mut buckets = BTreeMap::<_, Days<'a>>::new();
    for m in measurements {
        if m.evidence.first_seen_ms > grouping.as_of_ms || !locations.contains_key(&m.anchor) {
            continue;
        }
        let Some((issuer, item, _, day)) = publication(&m.anchor.url) else {
            continue;
        };
        if issuer != m.series.issuer() {
            continue;
        }
        if !m.series.valid_period(m.period)
            || m.period > day
            || m.evidence.section.trim().is_empty()
            || m.evidence.section.len() > 256
            || m.evidence.excerpt.trim().is_empty()
            || m.evidence.excerpt.len() > 16_384
            || matches!(m.kind, Kind::Revision { previous } if previous == m.value)
        {
            return Err(Error::Invalid);
        }
        if m.kind == Kind::Restatement {
            continue;
        }
        buckets
            .entry((m.anchor.source, m.series, m.period))
            .or_default()
            .entry(day)
            .or_default()
            .entry(item)
            .or_default()
            .push(m);
    }
    Ok(buckets)
}

/// A bilingual publication is one candidate only when its originals belong
/// to the same coherent group and agree on version, kind and value. Select an
/// actual measured original by availability, then stable identity and evidence.
fn candidate<'a>(
    items: &[&'a Measurement],
    locations: &BTreeMap<&PassageId, usize>,
    grouping: &Grouping,
    origins: &BTreeMap<&str, BTreeSet<(u32, u32)>>,
) -> Option<&'a Measurement> {
    let first = *items.first()?;
    let group = *locations.get(&first.anchor)?;
    let (issuer, item, _, _) = publication(&first.anchor.url)?;
    let coherent = grouping.groups[group].members.iter().all(|member| {
        member.source == first.anchor.source
            && member.version == first.anchor.version
            && publication(&member.url).is_some_and(|(i, id, _, _)| i == issuer && id == item)
    });
    if !coherent {
        return None;
    }
    let mut languages = BTreeMap::<Language, &PassageId>::new();
    for &m in items {
        let (_, _, language, _) = publication(&m.anchor.url)?;
        if *locations.get(&m.anchor)? != group
            || m.anchor.version != first.anchor.version
            || m.value != first.value
            || m.kind != first.kind
            || origins.get(m.anchor.url.as_str())?.len() != 1
            || languages
                .insert(language, &m.anchor)
                .is_some_and(|old| old != &m.anchor)
        {
            return None;
        }
    }
    items
        .iter()
        .copied()
        .min_by_key(|m| (availability(m, grouping), &m.anchor, &m.evidence))
}

fn availability(m: &Measurement, grouping: &Grouping) -> u64 {
    grouping.first_seen[&m.anchor].max(m.evidence.first_seen_ms)
}

fn add_link(
    prior: &Measurement,
    next: &Measurement,
    locations: &BTreeMap<&PassageId, usize>,
    grouping: &Grouping,
    links: &mut Vec<Link>,
) {
    let Kind::Revision { previous } = next.kind else {
        return;
    };
    if previous != prior.value || locations[&next.anchor] == locations[&prior.anchor] {
        return;
    }
    links.push(Link {
        from: next.anchor.clone(),
        to: prior.anchor.clone(),
        from_evidence: next.evidence.clone(),
        to_evidence: prior.evidence.clone(),
        series: next.series,
        period: next.period,
        value: next.value,
        previous,
        available_ms: availability(next, grouping).max(availability(prior, grouping)),
    });
}
