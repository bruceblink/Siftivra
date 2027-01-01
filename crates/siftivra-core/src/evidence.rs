//! Frozen, pre-labelled evidence for one authorized source snapshot.
//! Labels come from review, **not** title similarity, publication order or clicks.
//! No text extraction, network access, source scoring or persistence here.
use crate::vnext::CanonicalArticleUrl;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_RECORDS: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Measure {
    PlannedCuts,
    ExecutedCuts,
    /// Basis points of the population with safe drinking water.
    WaterCoverageBps,
}

/// Nonzero dictionary IDs scoped to this snapshot. Occurrence identifies the
/// event, not the subject. Period identifies an exact reviewed reporting span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Claim {
    pub subject: u32,
    pub region: u32,
    pub occurrence: u32,
    pub period: u32,
    pub measure: Measure,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Citation {
    pub url: CanonicalArticleUrl,
    pub version: u32,
    pub passage: u32,
}

impl Citation {
    fn key(&self) -> (&str, u32, u32) {
        (self.url.as_str(), self.version, self.passage)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A reviewed evidence lineage. Only an explicit revision within the
    /// same claim and series can supersede an earlier observation.
    Primary {
        series: u32,
        revision: u32,
    },
    /// An explicit reference, never itself an independent observation.
    Copy(Citation),
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub claim: Claim,
    pub citation: Citation,
    pub observed_ms: u64,
    pub published_ms: u64,
    pub origin: Origin,
    /// None is an explicit withdrawal, not a report of zero.
    pub value: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    TooManyRecords,
    Invalid,
    Conflict,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Estimate {
    Unknown,
    Disputed,
    Reported(u32),
}

pub struct View<'a> {
    /// All visible citations, including old revisions and copies, by discovery.
    pub records: Vec<&'a Record>,
    /// One latest non-withdrawn primary per lineage, ordered by series ID.
    pub current: Vec<&'a Record>,
}

impl View<'_> {
    pub fn estimate(&self) -> Estimate {
        let mut values = self.current.iter().filter_map(|r| r.value);
        let Some(first) = values.next() else {
            return Estimate::Unknown;
        };
        if values.all(|v| v == first) {
            Estimate::Reported(first)
        } else {
            Estimate::Disputed
        }
    }
}

pub struct Evidence(BTreeMap<Claim, Vec<Record>>);

impl Evidence {
    /// Validate the whole snapshot before exposing any partial result.
    /// Identical repeats of a citation retain its earliest discovery.
    pub fn new(mut records: Vec<Record>) -> Result<Self, Error> {
        if records.len() > MAX_RECORDS {
            return Err(Error::TooManyRecords);
        }
        records.sort_by(|a, b| {
            (a.observed_ms, a.citation.key()).cmp(&(b.observed_ms, b.citation.key()))
        });
        let mut citations = BTreeMap::new();
        let mut revisions = BTreeSet::new();
        let mut groups = BTreeMap::<Claim, Vec<Record>>::new();
        for record in &records {
            record.validate()?;
            let key = (record.claim, record.citation.key());
            let metadata = (record.published_ms, &record.origin, record.value);
            if let Some(previous) = citations.insert(key, metadata) {
                if previous != metadata {
                    return Err(Error::Conflict);
                }
                continue;
            }
            if let Origin::Primary { series, revision } = record.origin
                && !revisions.insert((record.claim, series, revision))
            {
                return Err(Error::Conflict);
            }
            groups.entry(record.claim).or_default().push(record.clone());
        }
        Ok(Self(groups))
    }

    /// Caller must establish comparable definitions and disjoint affected
    /// populations. Never silently omit missing, withdrawn or disputed plans.
    pub fn disjoint_plan_total(&self, plans: &[Claim], as_of_ms: u64) -> Option<u64> {
        let first = plans.first()?;
        if plans.len() > self.0.len() {
            return None;
        }
        let mut seen = BTreeSet::new();
        plans.iter().try_fold(0_u64, |sum, &plan| {
            if plan.measure != Measure::PlannedCuts
                || plan.period != first.period
                || plan.region != first.region
                || !seen.insert(plan)
            {
                return None;
            }
            match self.view(plan, as_of_ms).estimate() {
                Estimate::Reported(n) => sum.checked_add(u64::from(n)),
                Estimate::Disputed | Estimate::Unknown => None,
            }
        })
    }

    /// Replay only what had been seen by the cutoff. A late older revision
    /// belongs in history but never wins by arrival order.
    pub fn view(&self, claim: Claim, as_of_ms: u64) -> View<'_> {
        let mut latest = BTreeMap::new();
        let mut records = Vec::new();
        for record in self.0.get(&claim).into_iter().flatten() {
            if record.observed_ms > as_of_ms {
                break;
            }
            records.push(record);
            if let Origin::Primary { series, revision } = record.origin {
                let slot = latest.entry(series).or_insert((revision, record));
                if revision > slot.0 {
                    *slot = (revision, record);
                }
            }
        }
        let current = latest
            .into_values()
            .filter_map(|(_, r)| r.value.map(|_| r))
            .collect();
        View { records, current }
    }
}

impl Record {
    fn validate(&self) -> Result<(), Error> {
        let c = self.claim;
        if [
            c.subject,
            c.region,
            c.occurrence,
            c.period,
            self.citation.version,
            self.citation.passage,
        ]
        .contains(&0)
            || self.published_ms > self.observed_ms
            || (c.measure == Measure::WaterCoverageBps && self.value.is_some_and(|v| v > 10000))
        {
            return Err(Error::Invalid);
        }
        match &self.origin {
            Origin::Primary { series: 0, .. } | Origin::Primary { revision: 0, .. } => {
                Err(Error::Invalid)
            }
            Origin::Copy(source)
                if source == &self.citation || source.version == 0 || source.passage == 0 =>
            {
                Err(Error::Invalid)
            }
            _ => Ok(()),
        }
    }
}
