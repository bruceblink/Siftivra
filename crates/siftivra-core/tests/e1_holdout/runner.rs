//! Replay receives only report data and a fixed vocabulary. Labels enter after grouping.
use super::{
    fixture::{Data, millis},
    metrics::{self, Candidates, Pairs, Timeline, Updates},
};
use siftivra_core::event_clues::{self, Clue, Kind, Rules};
use siftivra_core::event_groups::{Observation, PassageId, seismic, statistical};
use siftivra_core::local_filter::{PassageIndex, Report, filter_passages};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub const NAMES: [&str; 3] = ["singleton", "exact_fold", "rules_replay"];
type Identity = (u32, String, u32);
type Groups = [Vec<Vec<usize>>; 3];
type PassageOrigins = (BTreeMap<usize, usize>, BTreeMap<PassageId, usize>);

fn identity(report: &Report) -> Identity {
    (report.source, report.url.as_str().into(), report.version)
}

fn date(day: i32) -> Date {
    Date::from_julian_day(day).expect("validated date")
}

pub(super) struct Snapshot {
    pub(super) groups: Groups,
    pub(super) grouping: siftivra_core::event_groups::Grouping,
    candidates: Candidates,
    index: PassageIndex,
    passage_for: BTreeMap<usize, usize>,
}

#[derive(Clone, Copy)]
pub(super) enum ReplayMode {
    Seismic,
    Statistical,
}

/// Each fixture row contains one original nonempty line. Preserve the actual
/// offsets and provenance returned by the production passage index.
fn indexed_passages(
    index: &PassageIndex,
    ids: &BTreeMap<Identity, usize>,
) -> Result<PassageOrigins, String> {
    let mut passage_for = BTreeMap::new();
    let mut origins = BTreeMap::new();
    for (number, passage) in index.passages.iter().enumerate() {
        let group = &index.groups[passage.group];
        for report in &group.reports {
            let i = *ids.get(&identity(report)).ok_or("unknown indexed report")?;
            if passage_for.insert(i, number).is_some() {
                return Err("fixture must contain one nonempty passage per report".into());
            }
            if report
                .body
                .get(passage.bytes.clone())
                .is_none_or(|s| s.is_empty())
            {
                return Err("invalid original byte range".into());
            }
            let id = PassageId {
                source: report.source,
                url: report.url.clone(),
                version: report.version,
                start: passage.bytes.start,
                end: passage.bytes.end,
            };
            if origins.insert(id, i).is_some() {
                return Err("duplicate original passage".into());
            }
        }
    }
    Ok((passage_for, origins))
}

fn candidate_score(
    data: &Data,
    index: &PassageIndex,
    passage_for: &BTreeMap<usize, usize>,
) -> Candidates {
    let mut result = Candidates {
        queries: index.passages.len(),
        ..Candidates::default()
    };
    let candidates: Vec<_> = (0..index.passages.len())
        .map(|n| {
            let candidates = index.citation_candidates(n).expect("valid indexed passage");
            result.truncated += usize::from(candidates.truncated);
            candidates.passages
        })
        .collect();
    for (&a, &from) in passage_for {
        for (&b, &to) in passage_for {
            if index.passages[from].group == index.passages[to].group {
                continue;
            }
            let a_label = &data.labels[&data.reports[a].id].event;
            let b_label = &data.labels[&data.reports[b].id].event;
            if a_label.is_none() || a_label != b_label {
                continue;
            }
            let hit = candidates[from].contains(&to);
            result.eligible += 1;
            result.hits += usize::from(hit);
            if data.reports[a].language != data.reports[b].language {
                result.cross_eligible += 1;
                result.cross_hits += usize::from(hit);
            }
            if data.reports[a].report.source != data.reports[b].report.source {
                result.source_eligible += 1;
                result.source_hits += usize::from(hit);
            }
        }
    }
    result
}

pub(super) fn snapshot(
    data: &Data,
    observations: &[Observation],
    day: i32,
    rules: &Rules,
    mode: ReplayMode,
) -> Result<Snapshot, String> {
    let visible: Vec<_> = data
        .reports
        .iter()
        .enumerate()
        .filter(|(_, r)| r.seen <= day)
        .collect();
    let ids: BTreeMap<_, _> = visible
        .iter()
        .map(|(i, r)| (identity(&r.report), *i))
        .collect();
    let index = filter_passages(visible.iter().map(|(_, r)| r.report.clone()).collect())
        .map_err(|e| format!("passage filter: {e:?}"))?;
    let (passage_for, origins) = indexed_passages(&index, &ids)?;
    if passage_for.len() != visible.len() {
        return Err("missing indexed report".into());
    }
    let exact: Vec<Vec<usize>> = index
        .groups
        .iter()
        .map(|g| g.reports.iter().map(|r| ids[&identity(r)]).collect())
        .collect();
    let replay = match mode {
        ReplayMode::Seismic => seismic::replay(observations, rules, &[], millis(day)),
        ReplayMode::Statistical => statistical::replay(observations, rules, &[], millis(day)),
    }
    .map_err(|e| format!("event replay: {e:?}"))?;
    let mut grouped = Vec::new();
    for group in &replay.groups {
        let mut members = Vec::new();
        for id in &group.members {
            members.push(*origins.get(id).ok_or("replay returned unknown passage")?);
        }
        grouped.push(members);
    }
    let groups = [
        visible.iter().map(|(i, _)| vec![*i]).collect(),
        exact,
        grouped,
    ];
    let expected: BTreeSet<_> = visible.iter().map(|(i, _)| *i).collect();
    for method in &groups {
        let members: Vec<_> = method.iter().flatten().copied().collect();
        let actual: BTreeSet<_> = members.iter().copied().collect();
        if actual != expected || actual.len() != members.len() || method.iter().any(Vec::is_empty) {
            return Err("grouping does not partition visible reports".into());
        }
    }
    let candidates = candidate_score(data, &index, &passage_for);
    Ok(Snapshot {
        groups,
        grouping: replay,
        candidates,
        index,
        passage_for,
    })
}

#[derive(Default)]
struct Coverage {
    singleton_reports: usize,
    /// Missing subject, action, region, notice and occurrence, respectively.
    missing: [usize; 5],
}

/// Descriptive clue coverage, not a determination of why any pair failed to join.
fn singleton_coverage(snapshot: &Snapshot, rules: &Rules) -> Result<Coverage, String> {
    let mut result = Coverage::default();
    for group in &snapshot.groups[2] {
        if group.len() != 1 {
            continue;
        }
        result.singleton_reports += 1;
        let number = snapshot.passage_for[&group[0]];
        let clues = event_clues::extract(&snapshot.index, number, rules)
            .map_err(|e| format!("clue extraction: {e:?}"))?;
        let mut present = [false; 5];
        for clue in clues.clues {
            let field = match clue.value {
                Clue::Literal {
                    kind: Kind::Subject,
                    ..
                } => Some(0),
                Clue::Literal {
                    kind: Kind::Action, ..
                } => Some(1),
                Clue::Literal {
                    kind: Kind::Region, ..
                } => Some(2),
                Clue::Notice => Some(3),
                Clue::Time {
                    role: event_clues::TimeRole::Occurrence,
                    ..
                } => Some(4),
                _ => None,
            };
            if let Some(field) = field {
                present[field] = true;
            }
        }
        for (count, present) in result.missing.iter_mut().zip(present) {
            *count += usize::from(!present);
        }
    }
    Ok(result)
}

pub struct Method {
    pub pairs: Pairs,
    pub updates: Updates,
}

struct Frame {
    day: i32,
    pairs: [Pairs; 3],
    candidates: Candidates,
}

pub struct ResultSet {
    pub cutoffs: usize,
    pub reports: usize,
    pub complete: usize,
    pub methods: [Method; 3],
    pub candidates: Candidates,
    coverage: Coverage,
    frames: Vec<Frame>,
}

impl ResultSet {
    pub fn print(&self) {
        for frame in &self.frames {
            println!(" cutoff={}", date(frame.day));
            for (name, pairs) in NAMES.iter().zip(&frame.pairs) {
                println!(" method={name}");
                pairs.print();
            }
            frame.candidates.print();
        }
        println!(" final timeline metrics");
        for (name, method) in NAMES.iter().zip(&self.methods) {
            println!(" method={name}");
            method.updates.print();
        }
        println!(
            " rule_singleton_reports={} missing_clues(subject,action,region,notice,occurrence)={:?}",
            self.coverage.singleton_reports, self.coverage.missing
        );
    }
}

/// The publication overlay is opt-in for the two statistical stories only.
pub fn evaluate_statistical(data: &Data, rules: &Rules) -> Result<ResultSet, String> {
    evaluate_mode(data, rules, ReplayMode::Statistical)
}

/// The cross-agency overlay is opt-in for the combined seismic story only.
pub fn evaluate_seismic(data: &Data, rules: &Rules) -> Result<ResultSet, String> {
    evaluate_mode(data, rules, ReplayMode::Seismic)
}

fn evaluate_mode(data: &Data, rules: &Rules, mode: ReplayMode) -> Result<ResultSet, String> {
    let days: BTreeSet<_> = data.reports.iter().map(|r| r.seen).collect();
    let last = *days.last().ok_or("empty story")?;
    // Replay sees the full observation list and must enforce its own cutoff.
    let observations: Vec<_> = data
        .reports
        .iter()
        .map(|r| Observation {
            report: r.report.clone(),
            first_seen_ms: millis(r.seen),
        })
        .collect();
    let mut timelines: [Timeline; 3] = std::array::from_fn(|_| Timeline::default());
    let mut frames = Vec::new();
    let mut final_coverage = None;
    for &day in &days {
        let snapshot = snapshot(data, &observations, day, rules, mode)?;
        for (timeline, groups) in timelines.iter_mut().zip(&snapshot.groups) {
            timeline.observe(data, day, groups);
        }
        if day == last {
            final_coverage = Some(singleton_coverage(&snapshot, rules)?);
        }
        frames.push(Frame {
            day,
            pairs: std::array::from_fn(|i| metrics::pairs(data, &snapshot.groups[i])),
            candidates: snapshot.candidates,
        });
    }
    let final_frame = frames.last().expect("nonempty timeline");
    let mut timelines = timelines.into_iter();
    let methods = std::array::from_fn(|i| Method {
        pairs: final_frame.pairs[i].clone(),
        updates: timelines.next().expect("three methods").finish(last),
    });
    // Move final candidate counts without changing the per-cutoff output.
    let candidates = Candidates {
        hits: final_frame.candidates.hits,
        eligible: final_frame.candidates.eligible,
        cross_hits: final_frame.candidates.cross_hits,
        cross_eligible: final_frame.candidates.cross_eligible,
        source_hits: final_frame.candidates.source_hits,
        source_eligible: final_frame.candidates.source_eligible,
        truncated: final_frame.candidates.truncated,
        queries: final_frame.candidates.queries,
    };
    Ok(ResultSet {
        cutoffs: days.len(),
        reports: data.reports.len(),
        complete: data.reports.iter().filter(|r| r.report.complete).count(),
        methods,
        candidates,
        coverage: final_coverage.expect("final day"),
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{Entry, Label};
    use super::*;
    use siftivra_core::vnext::CanonicalArticleUrl;

    #[test]
    fn gold_changes_scores_without_changing_production_groups_or_index() {
        let mut reports = Vec::new();
        let mut labels = BTreeMap::new();
        for (i, (url, body, source)) in [
            (
                "https://www150.statcan.gc.ca/n1/daily-quotidien/320417/dq320417a-eng.htm",
                "Synthetic English release.",
                1,
            ),
            (
                "https://www150.statcan.gc.ca/n1/daily-quotidien/320417/dq320417a-fra.htm",
                "Publication fictive.",
                1,
            ),
            ("https://example.test/other", "unrelated report", 2),
        ]
        .into_iter()
        .enumerate()
        {
            let id = format!("r{i}");
            reports.push(Entry {
                id: id.clone(),
                language: "en".into(),
                seen: 2_440_588 + i as i32,
                report: Report {
                    source,
                    version: 1,
                    event_day: None,
                    complete: false,
                    url: CanonicalArticleUrl::parse(url).unwrap(),
                    title: "Synthetic".into(),
                    body: body.into(),
                },
            });
            labels.insert(
                id,
                Label {
                    event: Some("a".into()),
                    update: None,
                    correction: false,
                },
            );
        }
        let mut data = Data { reports, labels };
        let observations: Vec<_> = data
            .reports
            .iter()
            .map(|r| Observation {
                report: r.report.clone(),
                first_seen_ms: millis(r.seen),
            })
            .collect();
        let rules = super::super::rules::frozen();
        // Future observations must have no effect on the earlier replay.
        let early = statistical::replay(&observations, &rules, &[], millis(2_440_588)).unwrap();
        let prefix =
            statistical::replay(&observations[..1], &rules, &[], millis(2_440_588)).unwrap();
        assert_eq!(early, prefix);
        let early_snapshot = snapshot(
            &data,
            &observations,
            2_440_588,
            &rules,
            ReplayMode::Statistical,
        )
        .unwrap();
        assert_eq!(early_snapshot.groups[2], vec![vec![0]]);
        let before = snapshot(
            &data,
            &observations,
            2_440_589,
            &rules,
            ReplayMode::Statistical,
        )
        .unwrap();
        assert_eq!(before.groups[2].len(), 1);
        data.labels.get_mut("r1").unwrap().event = Some("b".into());
        let after = snapshot(
            &data,
            &observations,
            2_440_589,
            &rules,
            ReplayMode::Statistical,
        )
        .unwrap();
        assert_eq!(before.groups, after.groups);
        assert_eq!(before.index, after.index);
        assert_ne!(metrics::pairs(&data, &after.groups[2]).distinct_joined, 0);
        assert_eq!(after.groups[2].iter().flatten().count(), 2);
    }
}
