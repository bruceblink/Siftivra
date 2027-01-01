//! Optional proposals for language versions of an official statistical publication.
//!
//! A match identifies a shared publication page, not equivalent passages, an
//! independent source, a verified claim, or a shared statistical event. Reports
//! may be excerpts. The caller must provide authorized originals and stable
//! source IDs. Each original remains addressable at its own byte offsets.
use super::{Error, Group, Grouping, Observation, PassageId, SplitEdit, split_barriers};
use crate::event_clues;
use std::collections::{BTreeMap, BTreeSet};

mod canada;
mod eurostat;
pub mod revisions;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Issuer {
    StatisticsCanada,
    Eurostat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Language {
    English,
    French,
}

/// Run the ordinary proposal first, then associate complementary language
/// versions of the same official publication. Only one nonempty original
/// passage per report is eligible. Multiple versions, unequal local version
/// numbers, conflicting source IDs, duplicate language candidates, and active
/// splits leave the original groups unchanged. Equal local versions do not
/// establish equivalent text or synchronized publication revisions. Future
/// observations and edits have no effect on this replay.
pub fn replay(
    observations: &[Observation],
    rules: &event_clues::Rules,
    edits: &[SplitEdit],
    as_of_ms: u64,
) -> Result<Grouping, Error> {
    let grouping = super::replay(observations, rules, edits, as_of_ms)?;
    let barriers = split_barriers(edits, as_of_ms, &grouping.first_seen)?;
    let mut url_origins = BTreeMap::<&str, BTreeSet<(u32, u32)>>::new();
    let mut publications = BTreeMap::<(Issuer, String), BTreeMap<PassageId, Language>>::new();
    for observation in observations.iter().filter(|o| o.first_seen_ms <= as_of_ms) {
        let report = &observation.report;
        url_origins
            .entry(report.url.as_str())
            .or_default()
            .insert((report.source, report.version));
        let Some((issuer, item, language, _)) = publication(&report.url) else {
            continue;
        };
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
        if grouping.first_seen.get(&passage) == Some(&observation.first_seen_ms) {
            publications
                .entry((issuer, item))
                .or_default()
                .insert(passage, language);
        }
    }
    let locations: BTreeMap<_, _> = grouping
        .groups
        .iter()
        .enumerate()
        .flat_map(|(index, group)| group.members.iter().map(move |id| (id, index)))
        .collect();
    let mut removed = BTreeSet::new();
    let mut additions = Vec::new();
    for candidates in publications.values() {
        let mut entries = candidates.iter();
        let (Some((left, a)), Some((right, b)), None) =
            (entries.next(), entries.next(), entries.next())
        else {
            continue;
        };
        if a == b
            || left.source != right.source
            || left.version != right.version
            || left.url == right.url
            || url_origins[left.url.as_str()].len() != 1
            || url_origins[right.url.as_str()].len() != 1
            || barriers.get(left).is_some_and(|ids| ids.contains(right))
        {
            continue;
        }
        let touched = BTreeSet::from([locations[left], locations[right]]);
        // Never split or partially absorb a group made by the ordinary replay.
        if touched.len() != 2
            || !touched.iter().all(|&index| {
                grouping.groups[index]
                    .members
                    .iter()
                    .all(|id| id == left || id == right)
            })
        {
            continue;
        }
        removed.extend(touched);
        let mut members = vec![left.clone(), right.clone()];
        members.sort();
        additions.push(Group { members });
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
    groups.sort_by(|a, b| a.members.cmp(&b.members));
    Ok(Grouping { groups, ..grouping })
}

fn publication(
    url: &crate::vnext::CanonicalArticleUrl,
) -> Option<(Issuer, String, Language, time::Date)> {
    if let Some((item, language, date)) = canada::parse(url) {
        return Some((Issuer::StatisticsCanada, item, language, date));
    }
    eurostat::parse(url).map(|(item, language, date)| (Issuer::Eurostat, item, language, date))
}
