//! Opt-in event proposals for an authorized snapshot. Typed clues propose groups;
//! they do not establish independent evidence, truth, or reading state. Original
//! passages remain addressable even when a proposal groups several origins.
use crate::event_clues::{self, Clue, Kind, TimeRole, TimeValue};
use crate::local_filter::{self, MAX_PASSAGES, MAX_REPORTS, Report};
use crate::vnext::CanonicalArticleUrl;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

mod relations;
pub mod seismic;
pub mod statistical;
pub use relations::{
    MAX_RELATIONS, RelationError, RelationKind, ReviewedRelation, resolve_relations,
};

/// An immutable location in one original report. Offsets are half-open UTF-8
/// byte offsets. URL ordering uses the canonical spelling, without changing URL
/// identity or its redacted Debug representation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PassageId {
    pub source: u32,
    pub url: CanonicalArticleUrl,
    pub version: u32,
    pub start: usize,
    pub end: usize,
}

impl Ord for PassageId {
    fn cmp(&self, other: &Self) -> Ordering {
        (
            self.source,
            self.url.as_str(),
            self.version,
            self.start,
            self.end,
        )
            .cmp(&(
                other.source,
                other.url.as_str(),
                other.version,
                other.start,
                other.end,
            ))
    }
}

impl PartialOrd for PassageId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Clone, Debug)]
pub struct Observation {
    pub report: Report,
    pub first_seen_ms: u64,
}

/// A reversible decision about exactly two original passages. The pair is
/// unordered. A later `separated: false` removes its barrier on replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitEdit {
    pub left: PassageId,
    pub right: PassageId,
    pub effective_ms: u64,
    pub separated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub members: Vec<PassageId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grouping {
    pub as_of_ms: u64,
    pub groups: Vec<Group>,
    /// All visible original passages, including exact-copy origins.
    pub first_seen: BTreeMap<PassageId, u64>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    TooMany,
    Invalid,
    Conflict,
    Filter(local_filter::Error),
    Clues(event_clues::Error),
}

/// Rebuild a proposal from the visible snapshot. Future observations and edits
/// cannot affect the result. Only complete, unambiguous typed signatures can
/// join. A split blocks every attempted group containing both endpoints.
///
/// The caller supplies authorized reports and a scoped clue vocabulary. This
/// operation performs no I/O and never changes reports or reading state.
pub fn replay(
    observations: &[Observation],
    rules: &event_clues::Rules,
    edits: &[SplitEdit],
    as_of_ms: u64,
) -> Result<Grouping, Error> {
    if observations.len() > MAX_REPORTS || edits.len() > MAX_PASSAGES {
        return Err(Error::TooMany);
    }
    let reports = visible_reports(observations, as_of_ms)?;
    let index =
        local_filter::filter_passages(reports.values().map(|(r, _)| (*r).clone()).collect())
            .map_err(Error::Filter)?;
    let Passages {
        first_seen,
        signatures,
    } = passage_signatures(&index, &reports, rules)?;
    let barriers = split_barriers(edits, as_of_ms, &first_seen)?;
    let groups = group_passages(&first_seen, &signatures, &barriers);
    Ok(Grouping {
        as_of_ms,
        groups,
        first_seen,
    })
}

type ReportKey<'a> = (u32, &'a str, u32);
type Reports<'a> = BTreeMap<ReportKey<'a>, (&'a Report, u64)>;
type Pair = (PassageId, PassageId);
type Barriers = BTreeMap<PassageId, BTreeSet<PassageId>>;

fn report_key(source: u32, url: &CanonicalArticleUrl, version: u32) -> ReportKey<'_> {
    (source, url.as_str(), version)
}

fn visible_reports(observations: &[Observation], as_of_ms: u64) -> Result<Reports<'_>, Error> {
    let mut reports = Reports::new();
    for observation in observations.iter().filter(|o| o.first_seen_ms <= as_of_ms) {
        let r = &observation.report;
        let key = report_key(r.source, &r.url, r.version);
        if let Some((previous, time)) = reports.get(&key) {
            if *previous != r || *time != observation.first_seen_ms {
                return Err(Error::Conflict);
            }
        } else {
            reports.insert(key, (r, observation.first_seen_ms));
        }
    }
    Ok(reports)
}

struct Passages {
    first_seen: BTreeMap<PassageId, u64>,
    signatures: BTreeMap<PassageId, Option<Signature>>,
}

/// Exact-copy filtering supplies one set of clues for every origin with the
/// same body. Expand its origins back into stable original passage IDs.
fn passage_signatures(
    index: &local_filter::PassageIndex,
    reports: &Reports<'_>,
    rules: &event_clues::Rules,
) -> Result<Passages, Error> {
    // The filter limits deduplicated lines. Also bound expanded origin lines
    // before extraction, since one exact-copy group can contain many reports.
    let expanded = index.passages.iter().fold(0usize, |count, passage| {
        count.saturating_add(index.groups[passage.group].reports.len())
    });
    if expanded > MAX_PASSAGES {
        return Err(Error::TooMany);
    }
    let mut first_seen = BTreeMap::new();
    let mut signatures = BTreeMap::new();
    for number in 0..index.passages.len() {
        let clues = event_clues::extract(index, number, rules).map_err(Error::Clues)?;
        let body = &index.groups[index.passages[number].group].reports[0].body;
        let signature = signature(&clues.clues, body);
        for origin in clues.origins {
            let key = report_key(origin.source, &origin.url, origin.version);
            let time = reports.get(&key).ok_or(Error::Invalid)?.1;
            let id = PassageId {
                source: origin.source,
                url: origin.url,
                version: origin.version,
                start: clues.bytes.start,
                end: clues.bytes.end,
            };
            first_seen.insert(id.clone(), time);
            signatures.insert(id, signature.clone());
        }
    }
    Ok(Passages {
        first_seen,
        signatures,
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Occurrence {
    Day(i32),
    Instant(i128),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Signature {
    subject: u32,
    action: u32,
    region: u32,
    occurrence: Occurrence,
    notice: String,
}

/// Notice text is scoped by the single subject. Repeated identical clues are
/// harmless; any ambiguity, conflicting value, or missing field refuses a
/// proposal. Civil dates and zoned instants retain distinct precision.
fn signature(clues: &[event_clues::LocatedClue], body: &str) -> Option<Signature> {
    let mut subject = BTreeSet::new();
    let mut action = BTreeSet::new();
    let mut region = BTreeSet::new();
    let mut occurrence = BTreeSet::new();
    let mut notice = BTreeSet::new();
    for clue in clues {
        match &clue.value {
            Clue::Literal { kind, ids } => {
                if ids.len() != 1 {
                    return None;
                }
                let target = match kind {
                    Kind::Subject => &mut subject,
                    Kind::Action => &mut action,
                    Kind::Region => &mut region,
                };
                target.insert(ids[0]);
            }
            Clue::Notice => {
                notice.insert(body.get(clue.bytes.clone())?.to_owned());
            }
            Clue::Time {
                role: TimeRole::Occurrence,
                value,
            } => {
                let value = match value {
                    TimeValue::Day(d) => Occurrence::Day(d.to_julian_day()),
                    TimeValue::Instant(t) => Occurrence::Instant(t.unix_timestamp_nanos()),
                    TimeValue::Month(..) | TimeValue::Year(..) => return None,
                };
                occurrence.insert(value);
            }
            Clue::Time { .. } => (),
        }
    }
    fn single<T: Ord>(values: BTreeSet<T>) -> Option<T> {
        (values.len() == 1)
            .then(|| values.into_iter().next())
            .flatten()
    }
    Some(Signature {
        subject: single(subject)?,
        action: single(action)?,
        region: single(region)?,
        occurrence: single(occurrence)?,
        notice: single(notice)?,
    })
}

fn pair(left: &PassageId, right: &PassageId) -> Pair {
    if left < right {
        (left.clone(), right.clone())
    } else {
        (right.clone(), left.clone())
    }
}

fn split_barriers(
    edits: &[SplitEdit],
    as_of_ms: u64,
    first_seen: &BTreeMap<PassageId, u64>,
) -> Result<Barriers, Error> {
    let mut history = BTreeMap::new();
    for edit in edits.iter().filter(|e| e.effective_ms <= as_of_ms) {
        if edit.left == edit.right
            || [&edit.left, &edit.right].iter().any(|id| {
                first_seen
                    .get(*id)
                    .is_none_or(|seen| *seen > edit.effective_ms)
            })
        {
            return Err(Error::Invalid);
        }
        let key = (pair(&edit.left, &edit.right), edit.effective_ms);
        if history
            .insert(key, edit.separated)
            .is_some_and(|v| v != edit.separated)
        {
            return Err(Error::Conflict);
        }
    }
    // BTreeMap orders each pair's commands by time. The last visible command wins.
    let mut current = BTreeMap::new();
    for ((pair, _), separated) in history {
        current.insert(pair, separated);
    }
    let mut barriers = Barriers::new();
    for ((left, right), split) in current {
        if split {
            barriers
                .entry(left.clone())
                .or_default()
                .insert(right.clone());
            barriers.entry(right).or_default().insert(left);
        }
    }
    Ok(barriers)
}

fn group_passages(
    first_seen: &BTreeMap<PassageId, u64>,
    signatures: &BTreeMap<PassageId, Option<Signature>>,
    barriers: &Barriers,
) -> Vec<Group> {
    let mut ordered: Vec<_> = first_seen.iter().collect();
    ordered.sort_by(|(a, at), (b, bt)| at.cmp(bt).then(a.cmp(b)));
    let mut buckets = BTreeMap::<Signature, Vec<Group>>::new();
    let mut groups = Vec::new();
    for (id, _) in ordered {
        let Some(signature) = &signatures[id] else {
            groups.push(Group {
                members: vec![id.clone()],
            });
            continue;
        };
        let candidates = buckets.entry(signature.clone()).or_default();
        let blocked = barriers.get(id);
        if let Some(group) = candidates.iter_mut().find(|g| {
            blocked.is_none_or(|blocked| g.members.iter().all(|member| !blocked.contains(member)))
        }) {
            group.members.push(id.clone());
        } else {
            candidates.push(Group {
                members: vec![id.clone()],
            });
        }
    }
    groups.extend(buckets.into_values().flatten());
    for group in &mut groups {
        group.members.sort();
    }
    groups.sort_by(|a, b| a.members.cmp(&b.members));
    groups
}
