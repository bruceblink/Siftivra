//! Keep grouping scores unchanged. Directed revision links are scored separately.
use super::{fixture, metrics, revision_fixture, rules, runner};
use siftivra_core::event_groups::{Observation, PassageId, statistical};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

type Edge = (String, String);

fn score(name: &str, predicted: &BTreeSet<Edge>, gold: &BTreeSet<Edge>) {
    let correct = predicted.intersection(gold).count();
    let false_links = predicted.difference(gold).count();
    let missed = gold.difference(predicted).count();
    let precision = if predicted.is_empty() {
        "N/A".into()
    } else {
        format!("{correct}/{}", predicted.len())
    };
    let recall = if gold.is_empty() {
        "N/A".into()
    } else {
        format!("{correct}/{}", gold.len())
    };
    println!(
        "  {name} correct={correct} false={false_links} missed={missed} precision={precision} recall={recall}"
    );
}

/// Project directed links through publication groups, then follow the directed
/// chain. These are reachable report pairs and remain separate from direct links.
fn reach(groups: &[Vec<String>], links: &BTreeSet<Edge>) -> Result<BTreeSet<Edge>, String> {
    let location: BTreeMap<_, _> = groups
        .iter()
        .enumerate()
        .flat_map(|(i, members)| members.iter().map(move |id| (id.clone(), i)))
        .collect();
    let mut paths = BTreeSet::new();
    for (from, to) in links {
        let a = *location
            .get(from)
            .ok_or("link source outside visible groups")?;
        let b = *location
            .get(to)
            .ok_or("link target outside visible groups")?;
        if a == b {
            return Err("revision link within one publication group".into());
        }
        paths.insert((a, b));
    }
    for k in 0..groups.len() {
        for i in 0..groups.len() {
            for j in 0..groups.len() {
                if paths.contains(&(i, k)) && paths.contains(&(k, j)) {
                    paths.insert((i, j));
                }
            }
        }
    }
    if (0..groups.len()).any(|i| paths.contains(&(i, i))) {
        return Err("revision cycle".into());
    }
    Ok(paths
        .into_iter()
        .flat_map(|(a, b)| {
            groups[a]
                .iter()
                .flat_map(move |from| groups[b].iter().map(move |to| (from.clone(), to.clone())))
        })
        .collect())
}

fn gold_groups(data: &fixture::Data, day: i32) -> Vec<Vec<String>> {
    let mut groups = BTreeMap::<String, Vec<String>>::new();
    for row in data.reports.iter().filter(|r| r.seen <= day) {
        let label = &data.labels[&row.id];
        // Gold update identifies the publication, including translated versions.
        let key = label
            .update
            .clone()
            .unwrap_or_else(|| format!("unlabelled:{}", row.id));
        groups.entry(key).or_default().push(row.id.clone());
    }
    groups.into_values().collect()
}

fn story(name: &str) -> Result<(usize, usize), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let data = fixture::load(&root.join("e1_holdout").join(name))?;
    let path = root.join("e1_revision_evidence").join(name);
    let evidence = revision_fixture::load(&path, &data)?;
    let gold = revision_fixture::gold(&path, &evidence)?;
    let ids: BTreeMap<PassageId, String> = evidence
        .anchors
        .iter()
        .map(|(id, p)| (p.clone(), id.clone()))
        .collect();
    let observations: Vec<_> = data
        .reports
        .iter()
        .map(|r| Observation {
            report: r.report.clone(),
            first_seen_ms: fixture::millis(r.seen),
        })
        .collect();
    let days: BTreeSet<_> = data.reports.iter().map(|r| r.seen).collect();
    let last_day = *days.last().ok_or("empty story")?;
    let mut timelines: [metrics::Timeline; 3] =
        std::array::from_fn(|_| metrics::Timeline::default());
    let mut totals = (0, 0);
    let mut first_visible = BTreeMap::<Edge, i32>::new();
    let covered: BTreeSet<_> = evidence.measurements.iter().map(|m| &m.anchor).collect();
    println!(
        "revision story={name} measurements={} covered_reports={}/{}",
        evidence.measurements.len(),
        covered.len(),
        data.reports.len()
    );
    for day in days {
        let snapshot = runner::snapshot(
            &data,
            &observations,
            day,
            &rules::frozen(),
            runner::ReplayMode::Statistical,
        )?;
        let links = statistical::revisions::replay(&snapshot.grouping, &evidence.measurements)
            .map_err(|e| format!("revision replay: {e:?}"))?;
        for link in &links {
            let available = snapshot.grouping.first_seen[&link.from]
                .max(snapshot.grouping.first_seen[&link.to])
                .max(link.from_evidence.first_seen_ms)
                .max(link.to_evidence.first_seen_ms);
            if link.available_ms != available || available > fixture::millis(day) {
                return Err("invalid link availability".into());
            }
        }
        let predicted: BTreeSet<Edge> = links
            .iter()
            .map(|l| {
                Ok((
                    ids.get(&l.from).ok_or("unknown link source")?.clone(),
                    ids.get(&l.to).ok_or("unknown link target")?.clone(),
                ))
            })
            .collect::<Result<_, String>>()?;
        if predicted.len() != links.len() {
            return Err("duplicate predicted link".into());
        }
        for edge in &predicted {
            if evidence.seen[&edge.0] > day || evidence.seen[&edge.1] > day {
                return Err("future link".into());
            }
            first_visible.entry(edge.clone()).or_insert(day);
        }
        let visible_gold: BTreeSet<_> = gold
            .iter()
            .filter(|(a, b)| evidence.seen[a] <= day && evidence.seen[b] <= day)
            .cloned()
            .collect();
        let gold_reach = reach(&gold_groups(&data, day), &visible_gold)?;
        println!(
            " cutoff={}",
            time::Date::from_julian_day(day).map_err(|_| "invalid cutoff")?
        );
        for ((method, groups), timeline) in runner::NAMES
            .iter()
            .zip(&snapshot.groups)
            .zip(&mut timelines)
        {
            timeline.observe(&data, day, groups);
            println!(" method={method}");
            metrics::pairs(&data, groups).print();
            let empty = BTreeSet::new();
            let direct = if *method == "rules_replay" {
                &predicted
            } else {
                &empty
            };
            score("direct", direct, &visible_gold);
            let projected = if *method == "rules_replay" {
                let groups: Vec<Vec<String>> = groups
                    .iter()
                    .map(|g| g.iter().map(|&i| data.reports[i].id.clone()).collect())
                    .collect();
                reach(&groups, direct)?
            } else {
                BTreeSet::new()
            };
            score("reachable_report_pairs", &projected, &gold_reach);
            if *method == "rules_replay" && (*direct != visible_gold || projected != gold_reach) {
                return Err(format!(
                    "{name}: revision links or projected pairs differ from visible gold at {day}"
                ));
            }
        }
        totals = (visible_gold.len(), gold_reach.len());
    }
    for (method, timeline) in runner::NAMES.iter().zip(timelines) {
        println!(" method={method} correction_display_timeline");
        timeline.finish(last_day).print();
    }
    for (edge, first) in first_visible {
        let expected = evidence.seen[&edge.0].max(evidence.seen[&edge.1]);
        println!(
            " relation={edge:?} first_visible={} delay_days={}",
            time::Date::from_julian_day(first).map_err(|_| "invalid visibility date")?,
            first - expected
        );
    }
    Ok(totals)
}

pub fn run() -> Result<(), String> {
    let canada = story("canada")?;
    let eurostat = story("eurostat")?;
    assert_eq!((canada.0 + eurostat.0, canada.1 + eurostat.1), (3, 16));
    Ok(())
}
