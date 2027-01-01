//! Frozen synthetic regression material. Labels never enter the retrieval input.
use sha2::{Digest, Sha256};
use siftivra_core::evidence::{Citation, Claim, Estimate, Evidence, Measure, Origin, Record};
use siftivra_core::local_filter::{PassageIndex, Report, filter_passages};
use siftivra_core::vnext::CanonicalArticleUrl;

#[derive(Clone, Copy)]
struct Archive {
    id: &'static str,
    source: u32,
    version: u32,
    seen: u64,
    day: Option<u32>,
    title: &'static str,
    body: &'static str,
    sha: &'static str,
    ranges: &'static [(usize, usize)],
}

macro_rules! archive {
    ($id:literal, $source:literal, $version:literal, $seen:literal, $day:expr,
     $title:literal, $file:literal, $sha:literal, $ranges:expr) => {
        Archive {
            id: $id,
            source: $source,
            version: $version,
            seen: $seen,
            day: $day,
            title: $title,
            body: include_str!(concat!("fixtures/synthetic_e1/", $file)),
            sha: $sha,
            ranges: $ranges,
        }
    };
}

const PLAN: Archive = archive!(
    "plan",
    1,
    1,
    10,
    Some(1),
    "Harbor notice H-17",
    "plan.txt",
    "12c5943429d92ae9524b8c093da15d21907476d1d6c37f23376595451c083578",
    &[(0, 83)]
);
const UNION: Archive = archive!(
    "union",
    2,
    1,
    20,
    Some(1),
    "Council roster",
    "union.txt",
    "81905718272fb7c8f1901dd251bf469c12d3d0792079967227ce2385cf99d576",
    &[(0, 84)]
);
// An explicit full copy has the same complete title, body and occurrence.
const COPY: Archive = Archive {
    id: "copy",
    source: 3,
    seen: 30,
    ..PLAN
};
const RELAY: Archive = archive!(
    "relay",
    4,
    1,
    35,
    Some(1),
    "Harbor notice and council response",
    "relay.txt",
    "e5e485b1c311084b632fa0623e4b0f0ca0948be3739674c932520446215b3b4e",
    &[(0, 89), (90, 180)]
);
// Version 2 is a revision at the same URL as version 1.
const REVISION: Archive = archive!(
    "plan",
    1,
    2,
    40,
    Some(1),
    "Harbor notice H-17 revised",
    "revision.txt",
    "a8764ab5f0bb1373b71acdde34858b38fc873bee40c1e4338bfea06d1e86da37",
    &[(0, 87), (88, 159)]
);
const LAWSUIT: Archive = archive!(
    "lawsuit",
    5,
    1,
    50,
    Some(4),
    "Council files suit",
    "lawsuit.txt",
    "bbe4082a1b98d94debecdb64f430e9cee8d9ac675c7b8ba4c327b26ae7a4ae79",
    &[(0, 82)]
);
const EAST: Archive = archive!(
    "east",
    6,
    1,
    60,
    Some(90),
    "East plant notice",
    "east.txt",
    "ca13252153275927de1cbc72792194b73cc3bbb1abb298d70e0ab26a28658d40",
    &[(0, 92)]
);
const ZH: Archive = archive!(
    "water-zh",
    11,
    1,
    10,
    Some(3),
    "北湾停水",
    "water_zh.txt",
    "1f8143556f113ddf75a2f0464eb131995952fb78c93d7ad84cbaeb6ed44b136e",
    &[(0, 86)]
);
const JA: Archive = archive!(
    "water-ja",
    12,
    1,
    20,
    Some(3),
    "北湾の給水停止",
    "water_ja.txt",
    "d4fa968db28a65eb1c8fbc61b757896521b91da480c9e6e903b6e1b4f097f81b",
    &[(0, 113)]
);
const EN: Archive = archive!(
    "water-en",
    13,
    1,
    30,
    Some(3),
    "North Bay water interruption",
    "water_en.txt",
    "eecb831673e7b0da6c85897925e3d6a37666a8bc7db7c2e8823315917ee45ded",
    &[(0, 109)]
);
const UNCLEAR: Archive = archive!(
    "unclear",
    14,
    1,
    40,
    None,
    "北湾供水调整",
    "unclear.txt",
    "871de2f984ef852cd9d533e150bb7668f9d8f908a054652470689a4f271be956",
    &[(0, 90)]
);
const DEVELOPMENT: &[Archive] = &[PLAN, UNION, COPY, RELAY, REVISION, LAWSUIT, EAST];
const CONTROL: &[Archive] = &[ZH, JA, EN, UNCLEAR];

impl Archive {
    fn url(self) -> CanonicalArticleUrl {
        CanonicalArticleUrl::parse(&format!("https://synthetic.example.test/{}", self.id)).unwrap()
    }

    fn report(self) -> Report {
        assert_eq!(
            format!("{:x}", Sha256::digest(self.body.as_bytes())),
            self.sha
        );
        Report {
            url: self.url(),
            version: self.version,
            source: self.source,
            event_day: self.day,
            complete: true,
            title: self.title.into(),
            body: self.body.into(),
        }
    }

    fn citation(self, line: u32) -> Citation {
        assert!((1..=self.ranges.len() as u32).contains(&line));
        Citation {
            url: self.url(),
            version: self.version,
            passage: line,
        }
    }
}

fn replay(story: &[Archive], cutoff: u64) -> PassageIndex {
    let reports = story
        .iter()
        .filter(|a| a.seen <= cutoff)
        .map(|a| a.report())
        .collect();
    let index = filter_passages(reports).unwrap();
    assert_eq!(
        index.groups.iter().map(|g| g.reports.len()).sum::<usize>(),
        story.iter().filter(|a| a.seen <= cutoff).count()
    );
    // Verify all visible versions, including copies folded into a shared group.
    for archive in story.iter().filter(|a| a.seen <= cutoff) {
        for (line, &(start, end)) in archive.ranges.iter().enumerate() {
            let passage = &index.passages[locate(&index, *archive, line + 1)];
            let report = index.groups[passage.group]
                .reports
                .iter()
                .find(|r| r.url == archive.url() && r.version == archive.version)
                .unwrap();
            assert_eq!(report.source, archive.source);
            assert_eq!(report.body, archive.body);
            assert_eq!(
                report.body.get(passage.bytes.clone()),
                archive.body.get(start..end)
            );
        }
    }
    index
}

fn locate(index: &PassageIndex, archive: Archive, line: usize) -> usize {
    let (start, end) = archive.ranges[line - 1];
    index
        .passages
        .iter()
        .position(|p| {
            p.bytes == (start..end)
                && index.groups[p.group].reports.iter().any(|r| {
                    r.url == archive.url()
                        && r.version == archive.version
                        && r.source == archive.source
                })
        })
        .expect("missing frozen passage")
}

fn retrieved(index: &PassageIndex, from: Archive, to: Archive) -> bool {
    let from = locate(index, from, 1);
    let to = locate(index, to, 1);
    index
        .citation_candidates(from)
        .unwrap()
        .passages
        .contains(&to)
}

// Human-reviewed labels are used only by assertions, never by filter_passages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Relation {
    SameEvent,
    Correction,
    FollowOn,
    DifferentEvent,
    Insufficient,
}

const LABELS: &[(Archive, Archive, Relation)] = &[
    (PLAN, UNION, Relation::SameEvent),
    (REVISION, PLAN, Relation::Correction),
    (LAWSUIT, PLAN, Relation::FollowOn),
    (EAST, PLAN, Relation::DifferentEvent),
    (ZH, JA, Relation::SameEvent),
    (ZH, EN, Relation::SameEvent),
    (JA, EN, Relation::SameEvent),
    (UNCLEAR, ZH, Relation::Insufficient),
];

#[test]
fn frozen_cutoffs_preserve_versions_copies_and_new_passages() {
    let before = replay(DEVELOPMENT, 29);
    assert_eq!(before.groups.len(), 2);
    let copied = replay(DEVELOPMENT, 30);
    assert_eq!(locate(&copied, PLAN, 1), locate(&copied, COPY, 1));
    let relay = replay(DEVELOPMENT, 35);
    assert_ne!(locate(&relay, PLAN, 1), locate(&relay, RELAY, 1));
    let addition = locate(&relay, RELAY, 2);
    assert_eq!(
        &RELAY.body[RELAY.ranges[1].0..RELAY.ranges[1].1],
        "The Harbor Workers Council disputes the figure and says its roster lists 800 planned cuts."
    );
    assert!(relay.citation_candidates(addition).is_some());
    let revised = replay(DEVELOPMENT, 40);
    assert_ne!(locate(&revised, PLAN, 1), locate(&revised, REVISION, 1));
    assert_ne!(locate(&revised, REVISION, 1), locate(&revised, REVISION, 2));
    assert_eq!(
        revised,
        replay(&DEVELOPMENT.iter().copied().rev().collect::<Vec<_>>(), 40)
    );
    let final_index = replay(DEVELOPMENT, 60);
    for (a, b, _) in LABELS.iter().filter(|(a, _, _)| a.source <= 6) {
        assert_ne!(locate(&final_index, *a, 1), locate(&final_index, *b, 1));
    }
}

const CUTS: Claim = Claim {
    subject: 1,
    region: 1,
    occurrence: 1,
    period: 1,
    measure: Measure::PlannedCuts,
};

fn record(a: Archive, line: u32, origin: Origin, value: u32) -> Record {
    Record {
        claim: CUTS,
        citation: a.citation(line),
        observed_ms: a.seen,
        published_ms: a.seen,
        origin,
        value: Some(value),
    }
}

#[test]
fn reviewed_lineage_preserves_disagreement_until_explicit_revision() {
    let primary = Origin::Primary {
        series: 1,
        revision: 1,
    };
    let council = Origin::Primary {
        series: 2,
        revision: 1,
    };
    let records = vec![
        record(PLAN, 1, primary, 1000),
        record(UNION, 1, council, 800),
        record(COPY, 1, Origin::Copy(PLAN.citation(1)), 1000),
        record(RELAY, 1, Origin::Copy(PLAN.citation(1)), 1000),
        record(RELAY, 2, Origin::Copy(UNION.citation(1)), 800),
        record(
            REVISION,
            1,
            Origin::Primary {
                series: 1,
                revision: 2,
            },
            800,
        ),
    ];
    let book = Evidence::new(records.clone()).unwrap();
    assert_eq!(book.view(CUTS, 9).estimate(), Estimate::Unknown);
    assert_eq!(book.view(CUTS, 10).estimate(), Estimate::Reported(1000));
    assert_eq!(book.view(CUTS, 35).estimate(), Estimate::Disputed);
    assert_eq!(book.view(CUTS, 35).current.len(), 2);
    let after = book.view(CUTS, 40);
    assert_eq!(after.records.len(), 6);
    assert_eq!(after.current.len(), 2);
    assert_eq!(after.estimate(), Estimate::Reported(800));
    assert!(
        after
            .current
            .iter()
            .any(|r| r.citation == REVISION.citation(1))
    );
    assert!(
        after
            .current
            .iter()
            .any(|r| r.citation == UNION.citation(1))
    );
    assert!(after.records.iter().any(|r| r.citation == PLAN.citation(1)));
    assert!(
        after
            .records
            .iter()
            .any(|r| r.citation == REVISION.citation(1))
    );
    assert!(
        book.view(CUTS, 39)
            .records
            .iter()
            .all(|r| r.citation != REVISION.citation(1))
    );
    assert_eq!(book.view(CUTS, 39).estimate(), Estimate::Disputed);
    let index = replay(DEVELOPMENT, 60);
    for r in after.records {
        let archive = DEVELOPMENT
            .iter()
            .find(|a| a.url() == r.citation.url && a.version == r.citation.version)
            .unwrap();
        let passage = &index.passages[locate(&index, *archive, r.citation.passage as usize)];
        let report = index.groups[passage.group]
            .reports
            .iter()
            .find(|report| report.url == r.citation.url && report.version == r.citation.version)
            .unwrap();
        let (start, end) = archive.ranges[r.citation.passage as usize - 1];
        assert_eq!(
            report.body.get(passage.bytes.clone()),
            archive.body.get(start..end)
        );
    }
    let east = Record {
        claim: Claim {
            region: 2,
            occurrence: 2,
            ..CUTS
        },
        ..record(
            EAST,
            1,
            Origin::Primary {
                series: 3,
                revision: 1,
            },
            60,
        )
    };
    let book = Evidence::new(records.into_iter().chain([east]).collect()).unwrap();
    assert_eq!(book.view(CUTS, 60).estimate(), Estimate::Reported(800));
}

#[test]
fn control_story_reports_lexical_limits_without_changing_ranking() {
    let index = replay(CONTROL, 40);
    let same: Vec<_> = LABELS
        .iter()
        .filter(|(a, _, relation)| a.source >= 11 && *relation == Relation::SameEvent)
        .collect();
    let hits = same
        .iter()
        .filter(|(a, b, _)| retrieved(&index, *a, *b))
        .count();
    assert_eq!(same.len(), 3);
    assert_eq!(
        hits, 1,
        "character bigrams miss both English cross-language pairs"
    );
    assert!(!retrieved(&index, ZH, EN));
    assert!(!retrieved(&index, JA, EN));
    assert_ne!(locate(&index, UNCLEAR, 1), locate(&index, ZH, 1));
    println!(
        "synthetic control: {hits}/{} labeled directed same-event pairs retrieved",
        same.len()
    );
}
