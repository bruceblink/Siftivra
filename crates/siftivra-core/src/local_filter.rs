//! Local, zero-feedback presentation filter for one authorized snapshot.
//! Exact copies can share a display row; lexical retrieval is not fact review.
use crate::vnext::CanonicalArticleUrl;
use std::collections::BTreeMap;

pub const MAX_REPORTS: usize = 512;
pub const MAX_TEXT_BYTES: usize = 16 * 1024;
pub const MAX_RELATED: usize = 8;
pub const MAX_QUERY_TERMS: usize = 128;

#[derive(Clone, PartialEq, Eq)]
pub struct Report {
    pub url: CanonicalArticleUrl,
    pub version: u32,
    pub source: u32,
    /// Resolved occurrence day, NOT publication day (nonzero ordinal).
    pub event_day: Option<u32>,
    /// False for excerpts, summaries and unknown completeness.
    pub complete: bool,
    pub title: String,
    pub body: String,
}

impl std::fmt::Debug for Report {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Report(<redacted>)")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub reports: Vec<Report>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Related {
    /// Index in the returned group array.
    pub from: usize,
    pub to: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Filtered {
    pub groups: Vec<Group>,
    /// Directed rank-ordered suggestions, never a merged event or evidence.
    pub related: Vec<Related>,
    /// Group indices where query terms were reduced to the budget.
    pub truncated_queries: Vec<usize>,
    /// Group indices where matching suggestions exceeded MAX_RELATED.
    pub truncated_results: Vec<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Invalid,
    Conflict,
    TooMany,
}

/// The caller must guarantee that this snapshot contains only authorized
/// material. All records, including copies, remain accessible in the result.
pub fn filter(mut reports: Vec<Report>) -> Result<Filtered, Error> {
    if reports.len() > MAX_REPORTS {
        return Err(Error::TooMany);
    }
    for report in &reports {
        if report.source == 0
            || report.version == 0
            || report.event_day == Some(0)
            || report.title.trim().is_empty()
            || report.body.trim().is_empty()
            || report.title.len().saturating_add(report.body.len()) > MAX_TEXT_BYTES
        {
            return Err(Error::Invalid);
        }
    }
    reports.sort_by(|a, b| {
        (a.source, a.url.as_str(), a.version).cmp(&(b.source, b.url.as_str(), b.version))
    });
    for pair in reports.windows(2) {
        let [a, b] = pair else { unreachable!() };
        if a.source == b.source && a.url == b.url && a.version == b.version && a != b {
            return Err(Error::Conflict);
        }
    }
    reports.dedup();
    let mut groups = Vec::<Group>::new();
    let mut copies = BTreeMap::new();
    for report in reports {
        // Never use lexical overlap, a chain of similar items, case-folded
        // text, missing event time or partial material to hide a report.
        let matched = if let (true, Some(day)) = (report.complete, report.event_day) {
            let next = groups.len();
            Some(
                *copies
                    .entry((day, report.title.clone(), report.body.clone()))
                    .or_insert(next),
            )
        } else {
            None
        };
        if let Some(index) = matched.filter(|&index| index < groups.len()) {
            groups[index].reports.push(report);
        } else {
            groups.push(Group {
                reports: vec![report],
            });
        }
    }
    let (related, truncated_queries, truncated_results) = suggestions(&groups);
    Ok(Filtered {
        groups,
        related,
        truncated_queries,
        truncated_results,
    })
}

type Term = (char, char);

fn terms(report: &Report) -> BTreeMap<Term, usize> {
    let mut counts = BTreeMap::new();
    for text in [&report.title, &report.body] {
        let mut prev = None;
        for ch in text.chars() {
            // Keep punctuation and spacing intact when testing exact copy
            // equality; for retrieval, avoid joining across word separators.
            if !ch.is_alphanumeric() {
                prev = None;
                continue;
            }
            let ch = ch.to_ascii_lowercase();
            if let Some(p) = prev {
                *counts.entry((p, ch)).or_default() += 1;
            }
            prev = Some(ch);
        }
    }
    counts
}

fn suggestions(groups: &[Group]) -> (Vec<Related>, Vec<usize>, Vec<usize>) {
    let docs: Vec<_> = groups.iter().map(|g| terms(&g.reports[0])).collect();
    let lengths: Vec<usize> = docs.iter().map(|doc| doc.values().sum()).collect();
    let total = lengths.iter().sum::<usize>();
    if total == 0 {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let mut postings = BTreeMap::<Term, Vec<(usize, usize)>>::new();
    for (index, doc) in docs.iter().enumerate() {
        for (&term, &count) in doc {
            postings.entry(term).or_default().push((index, count));
        }
    }
    let mean = total as f64 / groups.len() as f64;
    let mut output = Vec::new();
    let mut truncated_queries = Vec::new();
    let mut truncated_results = Vec::new();
    for (from, doc) in docs.iter().enumerate() {
        let mut scores = vec![0_f64; groups.len()];
        let mut query: Vec<_> = doc
            .keys()
            .filter(|term| postings[*term].len() > 1)
            .collect();
        if query.len() > MAX_QUERY_TERMS {
            query.sort_by_key(|term| (postings[*term].len(), **term));
            query.truncate(MAX_QUERY_TERMS);
            truncated_queries.push(from);
        }
        for term in query {
            let hits = &postings[term];
            let df = hits.len() as f64;
            let idf = (1.0 + (groups.len() as f64 - df + 0.5) / (df + 0.5)).ln();
            for &(to, count) in hits {
                if to == from {
                    continue;
                }
                let tf = count as f64;
                let norm = 1.2 * (0.25 + 0.75 * lengths[to] as f64 / mean);
                scores[to] += idf * tf * 2.2 / (tf + norm);
            }
        }
        let mut ranked: Vec<_> = scores
            .into_iter()
            .enumerate()
            .filter(|(_, score)| *score > 0.0)
            .collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        if ranked.len() > MAX_RELATED {
            truncated_results.push(from);
        }
        output.extend(
            ranked
                .into_iter()
                .take(MAX_RELATED)
                .map(|(to, _)| Related { from, to }),
        );
    }
    (output, truncated_queries, truncated_results)
}
