//! Scoring only. Gold never reaches the filter, clue rules, or replay.
use super::fixture::Data;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Debug, Clone)]
pub struct Pairs {
    pub same: usize,
    pub distinct: usize,
    pub unknown: usize,
    pub same_joined: usize,
    pub cross_source_same: usize,
    pub cross_source_joined: usize,
    pub distinct_joined: usize,
    pub unknown_joined: usize,
}

impl Pairs {
    fn add(&mut self, other: &Self) {
        self.same += other.same;
        self.distinct += other.distinct;
        self.unknown += other.unknown;
        self.same_joined += other.same_joined;
        self.cross_source_same += other.cross_source_same;
        self.cross_source_joined += other.cross_source_joined;
        self.distinct_joined += other.distinct_joined;
        self.unknown_joined += other.unknown_joined;
    }

    pub fn print(&self) {
        println!(
            "  same={}/{} joined, distinct_joined={}/{}, unknown_joined={}/{}, misses={}, false_merges={}",
            self.same_joined,
            self.same,
            self.distinct_joined,
            self.distinct,
            self.unknown_joined,
            self.unknown,
            self.same - self.same_joined,
            self.distinct_joined
        );
        println!(
            "  cross_source_same_event joined={} missed={} total={}",
            self.cross_source_joined,
            self.cross_source_same - self.cross_source_joined,
            self.cross_source_same
        );
    }
}

/// One unordered pair of original reports, including exact copies. Unknown event
/// labels are counted separately and never treated as a positive or negative.
pub fn pairs(data: &Data, groups: &[Vec<usize>]) -> Pairs {
    let mut result = Pairs::default();
    let members: Vec<_> = groups
        .iter()
        .enumerate()
        .flat_map(|(g, members)| members.iter().map(move |&i| (g, i)))
        .collect();
    for (n, &(a_group, a)) in members.iter().enumerate() {
        for &(b_group, b) in &members[n + 1..] {
            let cross_source = data.reports[a].report.source != data.reports[b].report.source;
            let a = &data.labels[&data.reports[a].id].event;
            let b = &data.labels[&data.reports[b].id].event;
            let joined = a_group == b_group;
            match (a, b) {
                (Some(a), Some(b)) if a == b => {
                    result.same += 1;
                    result.same_joined += usize::from(joined);
                    result.cross_source_same += usize::from(cross_source);
                    result.cross_source_joined += usize::from(cross_source && joined);
                }
                (Some(_), Some(_)) => {
                    result.distinct += 1;
                    result.distinct_joined += usize::from(joined);
                }
                _ => {
                    result.unknown += 1;
                    result.unknown_joined += usize::from(joined);
                }
            }
        }
    }
    result
}

#[derive(Default, Debug)]
pub struct Candidates {
    pub hits: usize,
    pub eligible: usize,
    pub cross_hits: usize,
    pub cross_eligible: usize,
    pub source_hits: usize,
    pub source_eligible: usize,
    pub truncated: usize,
    pub queries: usize,
}

fn ratio(hits: usize, total: usize) -> String {
    if total == 0 {
        "no comparison (0/0)".into()
    } else {
        format!("{hits}/{total}")
    }
}

impl Candidates {
    fn add(&mut self, other: &Self) {
        self.hits += other.hits;
        self.eligible += other.eligible;
        self.cross_hits += other.cross_hits;
        self.cross_eligible += other.cross_eligible;
        self.source_hits += other.source_hits;
        self.source_eligible += other.source_eligible;
        self.truncated += other.truncated;
        self.queries += other.queries;
    }

    pub fn print(&self) {
        println!(
            "  citation_candidates@8={} cross_language={} cross_source={} result_truncated_queries={}/{}",
            ratio(self.hits, self.eligible),
            ratio(self.cross_hits, self.cross_eligible),
            ratio(self.source_hits, self.source_eligible),
            self.truncated,
            self.queries
        );
    }
}

#[derive(Default)]
pub struct Timeline {
    /// First eligible day and first display day, if any, for each correction.
    corrections: BTreeMap<String, (i32, Option<i32>)>,
    seen: BTreeSet<String>,
    hidden: Vec<(String, i32)>,
}

impl Timeline {
    /// A semantic update is eligible when any member first becomes visible.
    /// An update is displayed when any group representative carries it.
    pub fn observe(&mut self, data: &Data, day: i32, groups: &[Vec<usize>]) {
        let mut eligible = BTreeMap::new();
        let mut displayed = BTreeSet::new();
        for group in groups {
            let representative = group
                .iter()
                .copied()
                .min_by(|&a, &b| {
                    let a = &data.reports[a];
                    let b = &data.reports[b];
                    (
                        a.seen,
                        a.report.source,
                        a.report.url.as_str(),
                        a.report.version,
                        &a.id,
                    )
                        .cmp(&(
                            b.seen,
                            b.report.source,
                            b.report.url.as_str(),
                            b.report.version,
                            &b.id,
                        ))
                })
                .expect("nonempty group");
            if let Some(update) = &data.labels[&data.reports[representative].id].update {
                displayed.insert(update.clone());
            }
            for &i in group {
                let label = &data.labels[&data.reports[i].id];
                if let Some(update) = &label.update {
                    eligible.insert(update.clone(), label.correction);
                }
            }
        }
        for (update, correction) in eligible {
            if self.seen.insert(update.clone()) && !displayed.contains(&update) {
                self.hidden.push((update.clone(), day));
            }
            if correction {
                let (_, first_display) = self
                    .corrections
                    .entry(update.clone())
                    .or_insert((day, None));
                if displayed.contains(&update) && first_display.is_none() {
                    *first_display = Some(day);
                }
            }
        }
    }

    pub fn finish(self, last_day: i32) -> Updates {
        let corrections = self
            .corrections
            .into_iter()
            .map(|(id, (first, shown))| (id, shown.map(|day| day - first), last_day - first))
            .collect();
        Updates {
            eligible: self.seen.len(),
            hidden: self.hidden,
            corrections,
        }
    }
}

#[derive(Default)]
pub struct Updates {
    eligible: usize,
    hidden: Vec<(String, i32)>,
    corrections: Vec<(String, Option<i32>, i32)>,
}

impl Updates {
    pub fn print(&self) {
        println!(
            "  first_day_hidden_updates={}/{} ids_and_julian_days={:?}",
            self.hidden.len(),
            self.eligible,
            self.hidden
        );
        if self.corrections.is_empty() {
            println!("  correction_display_rate=N/A (no eligible corrections)");
        }
        println!(
            "  corrections={} displayed={} censored={} (id, delay_days_or_none, followup_days)={:?}",
            self.corrections.len(),
            self.corrections
                .iter()
                .filter(|(_, d, _)| d.is_some())
                .count(),
            self.corrections
                .iter()
                .filter(|(_, d, _)| d.is_none())
                .count(),
            self.corrections
        );
    }
}

#[derive(Default)]
struct MethodTotal {
    pairs: Pairs,
    eligible_updates: usize,
    hidden_updates: usize,
    corrections: usize,
    shown: usize,
    censored: usize,
    delay_sum: i64,
    censored_followup_sum: i64,
}

impl MethodTotal {
    fn add(&mut self, pairs: &Pairs, updates: &Updates) {
        self.pairs.add(pairs);
        self.eligible_updates += updates.eligible;
        self.hidden_updates += updates.hidden.len();
        self.corrections += updates.corrections.len();
        for (_, delay, followup) in &updates.corrections {
            if let Some(delay) = delay {
                self.shown += 1;
                self.delay_sum += i64::from(*delay);
            } else {
                self.censored += 1;
                self.censored_followup_sum += i64::from(*followup);
            }
        }
    }

    fn print(&self) {
        self.pairs.print();
        println!(
            "  first_day_hidden_updates={}/{} corrections={} shown={} censored={} shown_delay_sum_days={} censored_followup_sum_days={}",
            self.hidden_updates,
            self.eligible_updates,
            self.corrections,
            self.shown,
            self.censored,
            self.delay_sum,
            self.censored_followup_sum
        );
    }
}

#[derive(Default)]
pub struct Totals {
    methods: [MethodTotal; 3],
    candidates: Candidates,
    reports: usize,
    complete: usize,
}

impl Totals {
    pub fn add(&mut self, result: &super::runner::ResultSet) {
        self.reports += result.reports;
        self.complete += result.complete;
        for (total, method) in self.methods.iter_mut().zip(&result.methods) {
            total.add(&method.pairs, &method.updates);
        }
        self.candidates.add(&result.candidates);
    }

    pub fn print(&self) {
        println!("reports={} complete={}", self.reports, self.complete);
        for (name, method) in super::runner::NAMES.iter().zip(&self.methods) {
            println!("method={name}");
            method.print();
        }
        self.candidates.print();
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::{Data, Entry, Label};
    use super::*;
    use siftivra_core::{local_filter::Report, vnext::CanonicalArticleUrl};

    #[test]
    fn accounting_counts_errors_unknowns_and_delayed_or_censored_updates() {
        let mut reports = Vec::new();
        let mut labels = BTreeMap::new();
        for (i, event, update, correction) in [
            (1, Some("a"), Some("initial"), false),
            (2, Some("a"), Some("revision"), true),
            (3, Some("b"), None, false),
            (4, None, None, false),
            (5, Some("a"), Some("unseen"), true),
        ] {
            let id = format!("r{i}");
            reports.push(Entry {
                id: id.clone(),
                language: "en".into(),
                seen: 100,
                report: Report {
                    source: i,
                    version: 1,
                    event_day: None,
                    complete: false,
                    url: CanonicalArticleUrl::parse(&format!("https://example.test/{i}")).unwrap(),
                    title: "Synthetic".into(),
                    body: "Synthetic".into(),
                },
            });
            labels.insert(
                id,
                Label {
                    event: event.map(str::to_owned),
                    update: update.map(str::to_owned),
                    correction,
                },
            );
        }
        let data = Data { reports, labels };
        let joined = vec![vec![0, 1, 2, 3, 4]];
        let counts = pairs(&data, &joined);
        assert_eq!((counts.same, counts.distinct, counts.unknown), (3, 3, 4));
        assert_eq!(
            (counts.cross_source_same, counts.cross_source_joined),
            (3, 3)
        );
        assert_eq!(
            (
                counts.same_joined,
                counts.distinct_joined,
                counts.unknown_joined
            ),
            (3, 3, 4)
        );
        let mut timeline = Timeline::default();
        timeline.observe(&data, 100, &joined);
        timeline.observe(&data, 102, &[vec![0, 2, 3, 4], vec![1]]);
        let updates = timeline.finish(102);
        assert_eq!(updates.eligible, 3);
        assert_eq!(updates.hidden.len(), 2);
        assert!(
            updates
                .corrections
                .contains(&("revision".into(), Some(2), 2))
        );
        assert!(updates.corrections.contains(&("unseen".into(), None, 2)));
    }
}
