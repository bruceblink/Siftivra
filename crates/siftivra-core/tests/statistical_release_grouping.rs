//! Synthetic publication identities. No frozen holdout records or labels enter these tests.
use siftivra_core::event_clues::{Kind, Literal, NoticeRule, Rules, TimeCue, TimeRole};
use siftivra_core::event_groups::{self, Grouping, Observation, PassageId, SplitEdit, statistical};
use siftivra_core::local_filter::Report;
use siftivra_core::vnext::CanonicalArticleUrl;
use std::collections::BTreeSet;

const CA_EN: &str = "https://www150.statcan.gc.ca/n1/daily-quotidien/320417/dq320417a-eng.htm";
const CA_FR: &str = "https://www150.statcan.gc.ca/n1/daily-quotidien/320417/dq320417a-fra.htm";
const EU_EN: &str = "https://ec.europa.eu/eurostat/en/web/products-euro-indicators/w/2-16042032-ap";
const EU_FR: &str = "https://ec.europa.eu/eurostat/fr/web/products-euro-indicators/w/2-16042032-ap";

fn observation(source: u32, url: &str, body: &str, seen: u64) -> Observation {
    Observation {
        report: Report {
            source,
            url: CanonicalArticleUrl::parse(url).unwrap(),
            version: 1,
            event_day: None,
            complete: false,
            title: "Synthetic release".into(),
            body: body.into(),
        },
        first_seen_ms: seen,
    }
}

fn passage(observation: &Observation) -> PassageId {
    let report = &observation.report;
    let text = report.body.trim();
    let start = report.body.len() - report.body.trim_start().len();
    PassageId {
        source: report.source,
        url: report.url.clone(),
        version: report.version,
        start,
        end: start + text.len(),
    }
}

fn memberships(grouping: &Grouping) -> BTreeSet<BTreeSet<PassageId>> {
    grouping
        .groups
        .iter()
        .map(|group| group.members.iter().cloned().collect())
        .collect()
}

fn expected(groups: &[&[PassageId]]) -> BTreeSet<BTreeSet<PassageId>> {
    groups
        .iter()
        .map(|group| group.iter().cloned().collect())
        .collect()
}

fn assert_baseline(observations: &[Observation], edits: &[SplitEdit], cutoff: u64) {
    let rules = Rules::default();
    assert_eq!(
        statistical::replay(observations, &rules, edits, cutoff).unwrap(),
        event_groups::replay(observations, &rules, edits, cutoff).unwrap()
    );
}

#[test]
fn complementary_pages_keep_original_offsets_and_first_seen() {
    let observations = [
        observation(11, CA_EN, "  Sample employment increased in March.  ", 10),
        observation(11, CA_FR, "\tÉchantillon de mars. ", 20),
        observation(12, EU_EN, "A synthetic estimate.", 12),
        observation(12, EU_FR, "Une estimation fictive.", 22),
    ];
    let ids = observations.each_ref().map(passage);
    let rules = Rules::default();
    let baseline = event_groups::replay(&observations, &rules, &[], 30).unwrap();
    assert_eq!(baseline.groups.len(), 4);
    let result = statistical::replay(&observations, &rules, &[], 30).unwrap();
    assert_eq!(memberships(&result), expected(&[&ids[..2], &ids[2..]]));
    assert_eq!(result.first_seen, baseline.first_seen);
    assert_eq!(result.first_seen[&ids[1]], 20);
    assert_eq!(ids[0].start, 2);
    assert_eq!(ids[1].start, 1);
    assert_eq!(
        &observations[1].report.body[ids[1].start..ids[1].end],
        "Échantillon de mars."
    );
    let reversed: Vec<_> = observations.into_iter().rev().collect();
    assert_eq!(
        statistical::replay(&reversed, &rules, &[], 30).unwrap(),
        result
    );
}

#[test]
fn publication_dates_and_items_separate_periods_and_estimate_stages() {
    let observations = [
        observation(11, CA_EN, "March preliminary estimate.", 10),
        observation(11, CA_FR, "Estimation préliminaire de mars.", 11),
        observation(
            11,
            &CA_EN.replace("320417", "320518"),
            "April estimate.",
            12,
        ),
        observation(
            11,
            &CA_FR.replace("320417", "320518"),
            "Estimation avril.",
            13,
        ),
        observation(
            11,
            &CA_EN.replace("17a-eng", "17b-eng"),
            "March revision.",
            14,
        ),
        observation(
            11,
            &CA_FR.replace("17a-fra", "17b-fra"),
            "Révision de mars.",
            15,
        ),
        observation(12, EU_EN, "First estimate.", 16),
        observation(12, EU_FR, "Première estimation.", 17),
        observation(
            12,
            &EU_EN.replace("16042032", "17052032"),
            "Revised estimate.",
            18,
        ),
        observation(
            12,
            &EU_FR.replace("16042032", "17052032"),
            "Estimation révisée.",
            19,
        ),
    ];
    let ids: Vec<_> = observations.iter().map(passage).collect();
    let result = statistical::replay(&observations, &Rules::default(), &[], 30).unwrap();
    assert_eq!(
        memberships(&result),
        expected(&[&ids[0..2], &ids[2..4], &ids[4..6], &ids[6..8], &ids[8..10]])
    );
}

#[test]
fn cutoff_and_reversible_splits_apply_to_the_overlay() {
    let observations = [
        observation(11, CA_EN, "Synthetic English.", 10),
        observation(11, CA_FR, "Texte fictif.", 20),
    ];
    let ids = observations.each_ref().map(passage);
    let edits = [
        SplitEdit {
            left: ids[0].clone(),
            right: ids[1].clone(),
            effective_ms: 30,
            separated: true,
        },
        SplitEdit {
            left: ids[1].clone(),
            right: ids[0].clone(),
            effective_ms: 40,
            separated: false,
        },
    ];
    let rules = Rules::default();
    let early = statistical::replay(&observations, &rules, &edits, 15).unwrap();
    assert_eq!(memberships(&early), expected(&[&ids[..1]]));
    assert_eq!(
        early,
        statistical::replay(&observations[..1], &rules, &[], 15).unwrap()
    );
    let joined = statistical::replay(&observations, &rules, &edits, 25).unwrap();
    assert_eq!(memberships(&joined), expected(&[&ids]));
    let split = statistical::replay(&observations, &rules, &edits, 35).unwrap();
    assert_eq!(memberships(&split), expected(&[&ids[..1], &ids[1..]]));
    assert_eq!(
        statistical::replay(&observations, &rules, &edits, 45)
            .unwrap()
            .groups,
        joined.groups
    );
}

#[test]
fn competing_versions_sources_and_duplicate_languages_preserve_baseline() {
    let en = observation(11, CA_EN, "English original.", 10);
    let fr = observation(11, CA_FR, "Version française.", 20);
    let mut revision = observation(11, CA_EN, "English revision.\nAnother passage.", 30);
    revision.report.version = 2;
    let observations = [en.clone(), fr.clone(), revision];
    assert_baseline(&observations, &[], 30);
    assert_eq!(
        statistical::replay(&observations, &Rules::default(), &[], 25)
            .unwrap()
            .groups
            .len(),
        1
    );

    let mut other_source = en.clone();
    other_source.report.source = 22;
    assert_baseline(&[en.clone(), fr.clone(), other_source], &[], 30);
    let mut mismatched = fr.clone();
    mismatched.report.source = 22;
    assert_baseline(&[en.clone(), mismatched], &[], 30);
    let mut unaligned = fr.clone();
    unaligned.report.version = 2;
    assert_baseline(&[en.clone(), unaligned], &[], 30);
    // Repeating an identical observation is idempotent.
    assert_eq!(
        statistical::replay(
            &[en.clone(), fr.clone(), en.clone()],
            &Rules::default(),
            &[],
            30
        )
        .unwrap(),
        statistical::replay(&[en, fr], &Rules::default(), &[], 30).unwrap()
    );
}

#[test]
fn spoofed_urls_and_multi_passage_reports_do_not_add_links() {
    for url in [
        CA_FR.replace("www150.statcan.gc.ca", "www150.statcan.gc.ca.example.test"),
        format!("{CA_FR}?copy=1"),
        format!("{CA_FR}#fragment"),
        CA_FR.replace("320417/dq320417", "320418/dq320417"),
        EU_FR.replace("ec.europa.eu", "example.test"),
    ] {
        let en = if url.contains("eurostat") {
            EU_EN
        } else {
            CA_EN
        };
        assert_baseline(
            &[
                observation(11, en, "English.", 10),
                observation(11, &url, "Français.", 20),
            ],
            &[],
            30,
        );
    }
    let en = observation(11, CA_EN, "English.\nAnother passage.", 10);
    let fr = observation(11, CA_FR, "Texte français.", 20);
    assert_baseline(&[en, fr], &[], 30);
}

#[test]
fn an_existing_group_cannot_be_partially_absorbed_or_used_as_a_bridge() {
    let text = "Acme announced Tokyo H-17 occurred 2032-04-17.";
    let observations = [
        observation(11, CA_EN, text, 10),
        observation(11, CA_FR, "Texte français.", 20),
        observation(99, "https://example.test/other", text, 30),
    ];
    let rules = Rules {
        literals: [
            (Kind::Subject, 1, "Acme"),
            (Kind::Action, 2, "announced"),
            (Kind::Region, 3, "Tokyo"),
        ]
        .into_iter()
        .map(|(kind, id, text)| Literal {
            kind,
            id,
            text: text.into(),
        })
        .collect(),
        time_cues: vec![TimeCue {
            role: TimeRole::Occurrence,
            text: "occurred".into(),
        }],
        notices: vec![NoticeRule {
            prefix: "H".into(),
            numeric_parts: 1,
        }],
    };
    let baseline = event_groups::replay(&observations, &rules, &[], 30).unwrap();
    assert_eq!(baseline.groups.len(), 2);
    assert_eq!(
        statistical::replay(&observations, &rules, &[], 30).unwrap(),
        baseline
    );
}
