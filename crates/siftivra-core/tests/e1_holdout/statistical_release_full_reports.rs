//! Complete-body debug checks. The fixture loader validates gold identities,
//! but only report data enters the production replay. Source scope and text
//! omissions are documented in each debug fixture's README.
use super::fixture::{self, millis};
use siftivra_core::event_clues::Rules;
use siftivra_core::event_groups::{self, Grouping, Observation, PassageId, statistical};
use siftivra_core::local_filter::MAX_TEXT_BYTES;
use std::collections::BTreeSet;
use std::path::Path;

fn observations(issuer: &str, ids: [&str; 4], source: u32) -> [Observation; 4] {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/e1_statistical_debug")
        .join(issuer);
    let data = fixture::load(&dir).expect("invalid statistical debug fixture");
    assert_eq!(data.reports.len(), ids.len());
    std::array::from_fn(|i| {
        let entry = &data.reports[i];
        assert_eq!(entry.id, ids[i]);
        assert_eq!(entry.language, if i % 2 == 0 { "en" } else { "fr" });
        let report = &entry.report;
        assert_eq!(report.source, source);
        assert_eq!(report.version, 1);
        assert!(report.complete && report.event_day.is_none());
        assert!((1_001..=MAX_TEXT_BYTES).contains(&report.body.len()));
        assert_eq!(report.body, report.body.trim());
        assert!(!report.body.contains(['\r', '\n', '\u{2028}', '\u{2029}']));
        Observation {
            report: report.clone(),
            first_seen_ms: millis(entry.seen),
        }
    })
}

fn passage(observation: &Observation) -> PassageId {
    let report = &observation.report;
    PassageId {
        source: report.source,
        url: report.url.clone(),
        version: report.version,
        start: 0,
        end: report.body.len(),
    }
}

fn members(grouping: &Grouping) -> BTreeSet<BTreeSet<PassageId>> {
    grouping
        .groups
        .iter()
        .map(|group| group.members.iter().cloned().collect())
        .collect()
}

fn check_two_publications(observations: &[Observation; 4]) {
    let ids = observations.each_ref().map(passage);
    let rules = Rules::default();
    let first_day = observations[0].first_seen_ms;
    let second_day = observations[2].first_seen_ms;
    assert_eq!(first_day, observations[1].first_seen_ms);
    assert_eq!(second_day, observations[3].first_seen_ms);
    assert!(first_day < second_day);
    let base = event_groups::replay(observations, &rules, &[], second_day).unwrap();
    let result = statistical::replay(observations, &rules, &[], second_day).unwrap();
    assert_eq!(
        members(&result),
        BTreeSet::from([
            BTreeSet::from([ids[0].clone(), ids[1].clone()]),
            BTreeSet::from([ids[2].clone(), ids[3].clone()]),
        ])
    );
    assert_eq!(result.first_seen, base.first_seen);
    for (id, observation) in ids.iter().zip(observations) {
        assert_eq!(result.first_seen[id], observation.first_seen_ms);
    }
    // Later pages can repeat earlier statistics while remaining separate.
    let earlier = statistical::replay(observations, &rules, &[], first_day).unwrap();
    assert_eq!(
        members(&earlier),
        BTreeSet::from([BTreeSet::from([ids[0].clone(), ids[1].clone()])])
    );
    assert_eq!(earlier.first_seen.len(), 2);
}

#[test]
fn canada_adjacent_labour_force_releases() {
    let observations = observations(
        "canada",
        [
            "ca-debug-dec-en",
            "ca-debug-dec-fr",
            "ca-debug-jan-en",
            "ca-debug-jan-fr",
        ],
        1,
    );
    assert!(
        observations[0]
            .report
            .url
            .as_str()
            .ends_with("dq260109a-eng.htm")
    );
    assert!(
        observations[2]
            .report
            .url
            .as_str()
            .ends_with("dq260206a-eng.htm")
    );
    check_two_publications(&observations);
}

#[test]
fn multiline_canada_reports_keep_the_original_proposal() {
    let mut reports = observations(
        "canada",
        [
            "ca-debug-dec-en",
            "ca-debug-dec-fr",
            "ca-debug-jan-en",
            "ca-debug-jan-fr",
        ],
        1,
    );
    // Insert a paragraph boundary into the single-line debug input. Offsets
    // now refer to the altered test input, not the original web page.
    for report in &mut reports[..2] {
        report.report.body = report.report.body.replacen(' ', "\n", 1);
    }
    let rules = Rules::default();
    let as_of = reports[0].first_seen_ms;
    let base = event_groups::replay(&reports, &rules, &[], as_of).unwrap();
    assert!(base.first_seen.len() > 2);
    assert_eq!(
        statistical::replay(&reports, &rules, &[], as_of).unwrap(),
        base
    );
}

#[test]
fn eurostat_adjacent_quarters_and_prior_quarter_restatement() {
    let observations = observations(
        "eurostat",
        [
            "eu-debug-q3-en",
            "eu-debug-q3-fr",
            "eu-debug-q4-en",
            "eu-debug-q4-fr",
        ],
        2,
    );
    assert!(observations[0].report.body.contains("0.3% in the EU"));
    assert!(
        observations[2]
            .report
            .body
            .contains("third quarter of 2024, GDP had grown by 0.4% in both areas")
    );
    check_two_publications(&observations);
}
