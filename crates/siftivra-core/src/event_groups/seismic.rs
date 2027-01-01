//! Opt-in proposals for separately issued seismic estimates. A match preserves
//! every original passage and its own estimate. It says nothing about source
//! independence, accuracy, reading state, or whether the estimates agree.
use super::{Error, Group, Grouping, Observation, PassageId, SplitEdit, split_barriers};
use crate::event_clues;
use crate::local_filter::MAX_PASSAGES;
use std::collections::{BTreeMap, BTreeSet};
use time::OffsetDateTime;

mod fields;

/// Maximum number of comparisons between distinct agencies in one snapshot.
pub const MAX_CANDIDATE_PAIRS: usize = 65_536;
const MAX_TIME_DIFFERENCE_NS: i128 = 3_000_000_000;
const MAX_DISTANCE_KM: f64 = 10.0;
const EARTH_RADIUS_KM: f64 = 6_371.008_8;

/// Each agency issues its own local event identifiers. The agencies may share
/// underlying observations, so distinct values do not prove independent data.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Agency {
    EarthquakesCanada,
    Usgs,
}

/// An estimate attributed to one whole original passage. The local event ID
/// has meaning only within its issuing agency. Coordinates remain unmodified.
#[derive(Clone, Debug, PartialEq)]
pub struct Origin {
    pub passage: PassageId,
    pub agency: Agency,
    pub event_id: String,
    pub occurred: OffsetDateTime,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
}

/// Rebuild the existing proposal, then overlay matches from complete, single-line
/// reports visible at the cutoff. Exact original locations and first-seen times
/// must agree with the existing proposal. The reports are never modified.
pub fn replay(
    observations: &[Observation],
    rules: &event_clues::Rules,
    edits: &[SplitEdit],
    as_of_ms: u64,
) -> Result<Grouping, Error> {
    let grouping = super::replay(observations, rules, edits, as_of_ms)?;
    let mut origins = BTreeMap::new();
    for observation in observations.iter().filter(|o| o.first_seen_ms <= as_of_ms) {
        let report = &observation.report;
        if !report.complete {
            continue;
        }
        let line = report.body.trim();
        if line.is_empty() || line.contains(['\r', '\n', '\u{2028}', '\u{2029}']) {
            continue;
        }
        let start = report.body.len() - report.body.trim_start().len();
        let passage = PassageId {
            source: report.source,
            url: report.url.clone(),
            version: report.version,
            start,
            end: start + line.len(),
        };
        if grouping.first_seen.get(&passage) != Some(&observation.first_seen_ms) {
            continue;
        }
        if let Some(origin) = fields::parse(&passage, line) {
            if origin.passage != passage {
                return Err(Error::Invalid);
            }
            origins.insert(passage, origin);
        }
    }
    merge(grouping, &origins.into_values().collect::<Vec<_>>(), edits)
}

/// Propose only mutually unique cross-agency pairs. A local ID with conflicting
/// estimates disables this overlay for the entire snapshot, so conflicting
/// observations cannot disappear from the ambiguity check. Existing groups and
/// active split decisions remain intact. Multiple versions of one URL in a
/// bucket prevent an overlay for that pair. Such buckets still count as
/// alternatives. Invalid input or excess work is an error.
///
/// The caller must supply the edits and cutoff used to build `grouping`.
/// An active split already inside a supplied group is a conflict.
pub fn merge(
    grouping: Grouping,
    origins: &[Origin],
    edits: &[SplitEdit],
) -> Result<Grouping, Error> {
    if origins.len() > MAX_PASSAGES || edits.len() > MAX_PASSAGES {
        return Err(Error::TooMany);
    }
    let locations = validate_grouping(&grouping)?;
    let barriers = split_barriers(edits, grouping.as_of_ms, &grouping.first_seen)?;
    if barriers.iter().any(|(left, rights)| {
        rights
            .iter()
            .any(|right| locations[left] == locations[right])
    }) {
        return Err(Error::Conflict);
    }
    let (buckets, consistent) = bucket_origins(origins, &locations)?;
    if !consistent || buckets.len() < 2 {
        return Ok(grouping);
    }
    let peers = unique_peers(&buckets)?;
    let mut removed = BTreeSet::new();
    let mut additions = Vec::new();
    for (i, peer) in peers.iter().enumerate() {
        let Some(j) = *peer else { continue };
        if i >= j || peers[j] != Some(i) {
            continue;
        }
        if has_multiple_versions(&buckets[i]) || has_multiple_versions(&buckets[j]) {
            continue;
        }
        let members: BTreeSet<_> = buckets[i]
            .iter()
            .chain(&buckets[j])
            .map(|origin| &origin.passage)
            .collect();
        let touched: BTreeSet<_> = members.iter().map(|id| locations[*id]).collect();
        let contained = touched.iter().all(|&index| {
            grouping.groups[index]
                .members
                .iter()
                .all(|id| members.contains(id))
        });
        let separated = members.iter().any(|id| {
            barriers
                .get(*id)
                .is_some_and(|others| others.iter().any(|other| members.contains(other)))
        });
        if !contained || separated {
            continue;
        }
        removed.extend(touched);
        additions.push(Group {
            members: members.into_iter().cloned().collect(),
        });
    }
    if additions.is_empty() {
        return Ok(grouping);
    }
    let mut groups: Vec<_> = grouping
        .groups
        .into_iter()
        .enumerate()
        .filter_map(|(index, group)| (!removed.contains(&index)).then_some(group))
        .chain(additions)
        .collect();
    for group in &mut groups {
        group.members.sort();
    }
    groups.sort_by(|a, b| a.members.cmp(&b.members));
    Ok(Grouping { groups, ..grouping })
}

/// Require a partition of the visible original passages before using group
/// membership as a boundary. No passage may occur in two groups.
fn validate_grouping(grouping: &Grouping) -> Result<BTreeMap<PassageId, usize>, Error> {
    if grouping.first_seen.len() > MAX_PASSAGES || grouping.groups.len() > MAX_PASSAGES {
        return Err(Error::TooMany);
    }
    let mut locations = BTreeMap::new();
    for (index, group) in grouping.groups.iter().enumerate() {
        if group.members.is_empty() {
            return Err(Error::Invalid);
        }
        for id in &group.members {
            if id.source == 0
                || id.version == 0
                || id.start >= id.end
                || grouping
                    .first_seen
                    .get(id)
                    .is_none_or(|time| *time > grouping.as_of_ms)
                || locations.insert(id.clone(), index).is_some()
            {
                return Err(Error::Invalid);
            }
        }
    }
    if locations.len() != grouping.first_seen.len() {
        return Err(Error::Invalid);
    }
    Ok(locations)
}

/// Bucket translation copies by issuer and local ID. Compare instants in UTC
/// nanoseconds so different offset spellings of the same time agree.
fn bucket_origins<'a>(
    origins: &'a [Origin],
    locations: &BTreeMap<PassageId, usize>,
) -> Result<(Vec<Vec<&'a Origin>>, bool), Error> {
    let mut seen = BTreeSet::new();
    let mut buckets = BTreeMap::<(Agency, &str), Vec<&Origin>>::new();
    let mut consistent = true;
    for origin in origins {
        if !locations.contains_key(&origin.passage)
            || !seen.insert(&origin.passage)
            || !valid_event_id(&origin.event_id)
            || !origin.latitude_deg.is_finite()
            || !(-90.0..=90.0).contains(&origin.latitude_deg)
            || !origin.longitude_deg.is_finite()
            || !(-180.0..=180.0).contains(&origin.longitude_deg)
        {
            return Err(Error::Invalid);
        }
        let bucket = buckets
            .entry((origin.agency, &origin.event_id))
            .or_default();
        if let Some(first) = bucket.first() {
            consistent &= first.occurred.unix_timestamp_nanos()
                == origin.occurred.unix_timestamp_nanos()
                && first.latitude_deg == origin.latitude_deg
                && first.longitude_deg == origin.longitude_deg;
        }
        bucket.push(origin);
    }
    Ok((buckets.into_values().collect(), consistent))
}

/// Local IDs are opaque, case-sensitive ASCII identifiers within one agency.
fn valid_event_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A later version can contain a material correction even when the parsed
/// coordinates and time remain unchanged. Preserve strict grouping in that case.
fn has_multiple_versions(bucket: &[&Origin]) -> bool {
    let mut versions = BTreeMap::new();
    bucket.iter().any(|origin| {
        versions
            .insert(origin.passage.url.as_str(), origin.passage.version)
            .is_some_and(|version| version != origin.passage.version)
    })
}

/// Count all compatible alternatives before applying group or split constraints.
/// A split therefore cannot turn an ambiguous match into a unique one.
fn unique_peers(buckets: &[Vec<&Origin>]) -> Result<Vec<Option<usize>>, Error> {
    let mut counts = vec![0usize; buckets.len()];
    let mut peers = vec![None; buckets.len()];
    let mut comparisons = 0;
    for i in 0..buckets.len() {
        for j in i + 1..buckets.len() {
            let (a, b) = (buckets[i][0], buckets[j][0]);
            if a.agency == b.agency {
                continue;
            }
            comparisons += 1;
            if comparisons > MAX_CANDIDATE_PAIRS {
                return Err(Error::TooMany);
            }
            if compatible(a, b) {
                counts[i] += 1;
                counts[j] += 1;
                peers[i] = Some(j);
                peers[j] = Some(i);
            }
        }
    }
    for (peer, count) in peers.iter_mut().zip(counts) {
        if count != 1 {
            *peer = None;
        }
    }
    Ok(peers)
}

/// Inclusive experimental gates. Haversine handles longitude wraparound;
/// clamping avoids rounding outside the inverse trigonometric domain.
fn compatible(a: &Origin, b: &Origin) -> bool {
    if (a.occurred.unix_timestamp_nanos() - b.occurred.unix_timestamp_nanos()).abs()
        > MAX_TIME_DIFFERENCE_NS
    {
        return false;
    }
    let lat_a = a.latitude_deg.to_radians();
    let lat_b = b.latitude_deg.to_radians();
    let dlat = (lat_b - lat_a) / 2.0;
    let dlon = (b.longitude_deg - a.longitude_deg).to_radians() / 2.0;
    let h = (dlat.sin().powi(2) + lat_a.cos() * lat_b.cos() * dlon.sin().powi(2)).clamp(0.0, 1.0);
    let distance = 2.0 * EARTH_RADIUS_KM * h.sqrt().atan2((1.0 - h).sqrt());
    distance <= MAX_DISTANCE_KM
}
