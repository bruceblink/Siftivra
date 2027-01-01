//! Local, zero-feedback presentation filter for one authorized snapshot.
//! Exact copies can share a display row; lexical retrieval is not fact review.
use crate::vnext::CanonicalArticleUrl;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_PASSAGES: usize = 1024;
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
    /// Indices in Filtered.groups or PassageIndex.passages respectively.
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
pub fn filter(reports: Vec<Report>) -> Result<Filtered, Error> {
    let groups = group_reports(reports)?;
    let docs = groups
        .iter()
        .enumerate()
        .map(|(group, g)| {
            let report = &g.reports[0];
            Document {
                group,
                terms: terms([report.title.as_str(), report.body.as_str()]),
            }
        })
        .collect::<Vec<_>>();
    let (related, truncated_queries, truncated_results) = suggestions(&docs);
    Ok(Filtered {
        groups,
        related,
        truncated_queries,
        truncated_results,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub struct Passage {
    /// All reports in this group share the same body, preserving every URL and version.
    pub group: usize,
    /// Half-open UTF-8 byte range in the original, unnormalized body.
    pub bytes: std::ops::Range<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PassageIndex {
    pub groups: Vec<Group>,
    pub passages: Vec<Passage>,
    /// Directed lexical suggestions between passages; never event identities.
    pub related: Vec<Related>,
    /// Passage indices where the shared term budget was exceeded.
    pub truncated_queries: Vec<usize>,
    /// Passage indices with more distinct target groups than MAX_RELATED.
    pub truncated_results: Vec<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct CitationCandidates {
    /// Indices into the originating snapshot, not confirmed citations.
    pub passages: Vec<usize>,
    /// At least one candidate was omitted by the result limit.
    pub truncated: bool,
}

impl PassageIndex {
    /// Expand one selected passage on demand. A roundup can contain both a new
    /// statistic and a revision. Preserve every outgoing rank, then use spare
    /// slots for lines pointing back to this passage in stable snapshot order.
    /// This is one hop only, never a transitive link or an event merge.
    pub fn citation_candidates(&self, from: usize) -> Option<CitationCandidates> {
        self.passages.get(from)?;
        let direct = self.related.iter().filter(|r| r.from == from).map(|r| r.to);
        let inverse = self.related.iter().filter(|r| r.to == from).map(|r| r.from);
        let mut result = CitationCandidates {
            passages: Vec::new(),
            truncated: self.truncated_results.contains(&from),
        };
        let mut seen = BTreeSet::new();
        for id in direct.chain(inverse) {
            let passage = self.passages.get(id)?;
            let report = self.groups.get(passage.group)?.reports.first()?;
            let text = report.body.get(passage.bytes.clone())?;
            if !seen.insert((passage.group, text)) {
                continue;
            }
            if result.passages.len() == MAX_RELATED {
                result.truncated = true;
                break;
            }
            result.passages.push(id);
        }
        Some(result)
    }
}

/// Search nonempty body lines independently in a single authorized snapshot.
/// A roundup's headline and adjacent lines cannot create spurious shared terms.
pub fn filter_passages(reports: Vec<Report>) -> Result<PassageIndex, Error> {
    let groups = group_reports(reports)?;
    let mut passages = Vec::new();
    for (group, g) in groups.iter().enumerate() {
        let mut offset = 0;
        for raw in g.reports[0]
            .body
            .split_inclusive(['\r', '\n', '\u{2028}', '\u{2029}'])
        {
            let line = raw.trim();
            if !line.is_empty() {
                if passages.len() == MAX_PASSAGES {
                    return Err(Error::TooMany);
                }
                let start = offset + (raw.len() - raw.trim_start().len());
                passages.push(Passage {
                    group,
                    bytes: start..start + line.len(),
                });
            }
            offset += raw.len();
        }
    }
    let docs = passages
        .iter()
        .map(|p| Document {
            group: p.group,
            terms: terms([&groups[p.group].reports[0].body[p.bytes.clone()]]),
        })
        .collect::<Vec<_>>();
    let (related, truncated_queries, truncated_results) = suggestions(&docs);
    Ok(PassageIndex {
        groups,
        passages,
        related,
        truncated_queries,
        truncated_results,
    })
}

fn group_reports(mut reports: Vec<Report>) -> Result<Vec<Group>, Error> {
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
    Ok(groups)
}

type Term = (char, char);

struct Document {
    group: usize,
    terms: BTreeMap<Term, usize>,
}

fn terms<'a>(texts: impl IntoIterator<Item = &'a str>) -> BTreeMap<Term, usize> {
    let mut counts = BTreeMap::new();
    for text in texts {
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

fn suggestions(docs: &[Document]) -> (Vec<Related>, Vec<usize>, Vec<usize>) {
    let lengths: Vec<usize> = docs.iter().map(|doc| doc.terms.values().sum()).collect();
    let total = lengths.iter().sum::<usize>();
    if total == 0 {
        return (Vec::new(), Vec::new(), Vec::new());
    }
    let mut postings = BTreeMap::<Term, Vec<(usize, usize)>>::new();
    for (index, doc) in docs.iter().enumerate() {
        for (&term, &count) in &doc.terms {
            postings.entry(term).or_default().push((index, count));
        }
    }
    let mean = total as f64 / docs.len() as f64;
    let mut output = Vec::new();
    let mut truncated_queries = Vec::new();
    let mut truncated_results = Vec::new();
    for (from, doc) in docs.iter().enumerate() {
        let mut scores = vec![0_f64; docs.len()];
        let mut query: Vec<_> = doc
            .terms
            .keys()
            .filter(|term| {
                // Postings follow group order. Equal end groups mean that all
                // occurrences are in one report, even across repeated lines.
                let hits = &postings[*term];
                docs[hits[0].0].group != docs[hits[hits.len() - 1].0].group
            })
            .collect();
        if query.len() > MAX_QUERY_TERMS {
            query.sort_by_key(|term| (postings[*term].len(), **term));
            query.truncate(MAX_QUERY_TERMS);
            truncated_queries.push(from);
        }
        for term in query {
            let hits = &postings[term];
            let df = hits.len() as f64;
            let idf = (1.0 + (docs.len() as f64 - df + 0.5) / (df + 0.5)).ln();
            for &(to, count) in hits {
                if docs[to].group == doc.group {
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
        // Keep the strongest passage per destination, not eight lines from one report.
        let mut seen = BTreeSet::new();
        ranked.retain(|&(to, _)| seen.insert(docs[to].group));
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
