//! Synthetic official publication identities and independently reviewed measurements.
use siftivra_core::event_groups::{Group, Grouping, PassageId, statistical::revisions::*};
use siftivra_core::vnext::CanonicalArticleUrl;
use std::collections::BTreeMap;
use time::{Date, Month};

fn date(month: Month, day: u8) -> Date {
    Date::from_calendar_date(2032, month, day).unwrap()
}

fn canada(day: &str, language: &str) -> String {
    format!("https://www150.statcan.gc.ca/n1/daily-quotidien/{day}/dq{day}a-{language}.htm")
}

fn euro(day: &str, language: &str) -> String {
    format!("https://ec.europa.eu/eurostat/{language}/web/products-euro-indicators/w/2-{day}-ap")
}

fn measurement(
    url: &str,
    series: Series,
    period: Date,
    value: i32,
    kind: Kind,
    seen: u64,
) -> Measurement {
    Measurement {
        anchor: PassageId {
            source: 7,
            url: CanonicalArticleUrl::parse(url).unwrap(),
            version: 1,
            start: 2,
            end: 8,
        },
        series,
        period,
        value,
        kind,
        evidence: Evidence {
            section: "Table 1".into(),
            excerpt: format!("Reviewed synthetic value {value}."),
            first_seen_ms: seen,
        },
    }
}

fn grouping(measurements: &[Measurement], cutoff: u64) -> Grouping {
    let first_seen: BTreeMap<_, _> = measurements
        .iter()
        .map(|m| (m.anchor.clone(), 10))
        .collect();
    Grouping {
        as_of_ms: cutoff,
        groups: first_seen
            .keys()
            .cloned()
            .map(|id| Group { members: vec![id] })
            .collect(),
        first_seen,
    }
}

fn ca(day: &str, value: i32, kind: Kind, seen: u64) -> Measurement {
    measurement(
        &canada(day, "eng"),
        Series::CanadaEmploymentMonthlyChange,
        date(Month::January, 1),
        value,
        kind,
        seen,
    )
}

fn eu(day: &str, value: i32, kind: Kind, seen: u64) -> Measurement {
    measurement(
        &euro(day, "en"),
        Series::EuroAreaRealGdpQuarterlyChange,
        date(Month::January, 1),
        value,
        kind,
        seen,
    )
}

#[test]
fn chains_link_only_the_immediately_previous_official_publication() {
    type Make = fn(&str, i32, Kind, u64) -> Measurement;
    for (make, dates) in [
        (ca as Make, ["320215", "320315", "320415"]),
        (eu as Make, ["15022032", "15032032", "15042032"]),
    ] {
        let items = [
            make(dates[0], 4, Kind::Estimate, 10),
            make(dates[1], 3, Kind::Revision { previous: 4 }, 20),
            make(dates[2], 6, Kind::Revision { previous: 3 }, 30),
        ];
        let groups = grouping(&items, 50);
        let original = groups.clone();
        let links = replay(&groups, &items).unwrap();
        assert_eq!(links.len(), 2);
        assert!(links.iter().any(|l| l.from == items[1].anchor
            && l.to == items[0].anchor
            && l.from_evidence == items[1].evidence
            && l.to_evidence == items[0].evidence));
        assert!(links.iter().any(|l| l.from == items[2].anchor
            && l.to == items[1].anchor
            && l.previous == 3
            && l.value == 6
            && l.period == items[2].period
            && l.series == items[2].series));
        assert_eq!(groups, original);
        let reversed = items.into_iter().rev().collect::<Vec<_>>();
        assert_eq!(replay(&groups, &reversed).unwrap(), links);
    }
}

#[test]
fn no_shortcut_over_a_different_intervening_value() {
    let items = [
        ca("320215", 4, Kind::Estimate, 10),
        ca("320315", 3, Kind::Revision { previous: 4 }, 20),
        ca("320415", 6, Kind::Revision { previous: 4 }, 30),
    ];
    let links = replay(&grouping(&items, 50), &items).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].from, items[1].anchor);
}

#[test]
fn cutoff_uses_both_anchor_and_evidence_clocks() {
    let items = [
        ca("320215", 4, Kind::Estimate, 35),
        ca("320315", 3, Kind::Revision { previous: 4 }, 20),
    ];
    let mut groups = grouping(&items, 30);
    assert!(replay(&groups, &items).unwrap().is_empty());
    groups.as_of_ms = 40;
    groups.first_seen.insert(items[1].anchor.clone(), 38);
    let links = replay(&groups, &items).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].available_ms, 38);
    groups.as_of_ms = 37;
    groups.first_seen.remove(&items[1].anchor);
    groups
        .groups
        .retain(|g| !g.members.contains(&items[1].anchor));
    assert!(replay(&groups, &items).unwrap().is_empty());
}

#[test]
fn periods_and_restatements_do_not_interrupt_the_chain() {
    let mut items = [
        ca("320215", 4, Kind::Estimate, 10),
        ca("320315", 4, Kind::Restatement, 20),
        ca("320415", 3, Kind::Revision { previous: 4 }, 30),
        ca("320315", 99, Kind::Estimate, 20),
    ];
    items[3].period = date(Month::February, 1);
    items[3].anchor.url = CanonicalArticleUrl::parse(&canada("320316", "eng")).unwrap();
    let links = replay(&grouping(&items, 50), &items).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].to, items[0].anchor);
}

#[test]
fn bilingual_candidates_require_one_consistent_group() {
    let a = ca("320215", 4, Kind::Estimate, 10);
    let mut fr = a.clone();
    fr.anchor.url = CanonicalArticleUrl::parse(&canada("320215", "fra")).unwrap();
    let b = ca("320315", 3, Kind::Revision { previous: 4 }, 20);
    let items = [a.clone(), fr.clone(), b.clone()];
    let mut groups = grouping(&items, 50);
    assert!(replay(&groups, &items).unwrap().is_empty());
    groups.groups = vec![
        Group {
            members: vec![a.anchor.clone(), fr.anchor.clone()],
        },
        Group {
            members: vec![b.anchor.clone()],
        },
    ];
    assert_eq!(replay(&groups, &items).unwrap().len(), 1);
    fr.value = 5;
    assert!(replay(&groups, &[a, fr, b]).unwrap().is_empty());
}

#[test]
fn competing_versions_wrong_values_and_unsupported_urls_do_not_link() {
    let a = ca("320215", 4, Kind::Estimate, 10);
    let b = ca("320315", 3, Kind::Revision { previous: 4 }, 20);
    let mut other = a.clone();
    other.anchor.version = 2;
    other.value = 8;
    let items = [a.clone(), other, b.clone()];
    assert!(replay(&grouping(&items, 50), &items).unwrap().is_empty());
    let mut wrong = b.clone();
    wrong.kind = Kind::Revision { previous: 8 };
    let items = [a.clone(), wrong];
    assert!(replay(&grouping(&items, 50), &items).unwrap().is_empty());
    let mut unsupported = b;
    unsupported.anchor.url =
        CanonicalArticleUrl::parse("https://example.test/dq320315a-eng.htm").unwrap();
    let items = [a, unsupported];
    assert!(replay(&grouping(&items, 50), &items).unwrap().is_empty());
}

#[test]
fn same_day_competitors_block_the_next_revision_without_skipping() {
    let a = ca("320215", 4, Kind::Estimate, 10);
    let b = ca("320315", 3, Kind::Revision { previous: 4 }, 20);
    let mut competing = b.clone();
    competing.anchor.url =
        CanonicalArticleUrl::parse(&canada("320315", "eng").replace("a-eng", "b-eng")).unwrap();
    competing.value = 7;
    let c = ca("320415", 6, Kind::Revision { previous: 3 }, 30);
    let items = [a, b, competing, c];
    assert!(replay(&grouping(&items, 50), &items).unwrap().is_empty());
}

#[test]
fn unrelated_group_members_and_conflicting_origins_block_links() {
    let a = ca("320215", 4, Kind::Estimate, 10);
    let b = ca("320315", 3, Kind::Revision { previous: 4 }, 20);
    let mut unrelated = ca("320415", 8, Kind::Estimate, 30);
    unrelated.kind = Kind::Restatement;
    let items = [a.clone(), b.clone(), unrelated.clone()];
    let mut groups = grouping(&items, 50);
    groups.groups = vec![
        Group {
            members: vec![a.anchor.clone(), unrelated.anchor.clone()],
        },
        Group {
            members: vec![b.anchor.clone()],
        },
    ];
    assert!(replay(&groups, &items).unwrap().is_empty());

    unrelated.anchor = a.anchor.clone();
    unrelated.anchor.source = 99;
    let items = [a, b, unrelated];
    assert!(replay(&grouping(&items, 50), &items).unwrap().is_empty());
}

#[test]
fn malformed_evidence_periods_and_no_op_revisions_are_rejected() {
    use siftivra_core::event_groups::Error;
    let a = eu("15022032", 4, Kind::Estimate, 10);
    let mut invalid = a.clone();
    invalid.evidence.excerpt = "  ".into();
    assert_eq!(
        replay(&grouping(&[invalid.clone()], 50), &[invalid]),
        Err(Error::Invalid)
    );
    let mut invalid = a.clone();
    invalid.period = date(Month::February, 1);
    assert_eq!(
        replay(&grouping(&[invalid.clone()], 50), &[invalid]),
        Err(Error::Invalid)
    );
    let mut invalid = a.clone();
    invalid.period = date(Month::April, 1);
    assert_eq!(
        replay(&grouping(&[invalid.clone()], 50), &[invalid]),
        Err(Error::Invalid)
    );
    let mut invalid = a.clone();
    invalid.kind = Kind::Revision { previous: 4 };
    assert_eq!(
        replay(&grouping(&[invalid.clone()], 50), &[invalid]),
        Err(Error::Invalid)
    );
    let groups = grouping(std::slice::from_ref(&a), 50);
    assert_eq!(replay(&groups, &vec![a; 1025]), Err(Error::TooMany));
}

#[test]
fn repeated_measurements_are_idempotent_and_links_preserve_actual_evidence() {
    let a = eu("15022032", 4, Kind::Estimate, 12);
    let b = eu("15032032", 3, Kind::Revision { previous: 4 }, 25);
    let groups = grouping(&[a.clone(), b.clone()], 50);
    let expected = replay(&groups, &[a.clone(), b.clone()]).unwrap();
    let repeated = replay(&groups, &[b.clone(), a.clone(), b.clone(), a.clone()]).unwrap();
    assert_eq!(repeated, expected);
    assert_eq!(repeated.len(), 1);
    assert_eq!(repeated[0].available_ms, 25);
    assert_eq!(repeated[0].from_evidence, b.evidence);
    assert_eq!(repeated[0].to_evidence, a.evidence);
}
