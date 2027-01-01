//! Frozen synthetic cases from sections 4 and 8 of the product baseline.
use siftivra_core::evidence::*;
use siftivra_core::vnext::CanonicalArticleUrl;

const PLAN: Claim = Claim {
    subject: 1,
    region: 1,
    occurrence: 1,
    period: 2026,
    measure: Measure::PlannedCuts,
};

fn article(n: u32) -> Citation {
    Citation {
        url: CanonicalArticleUrl::parse(&format!("https://example.test/{n}")).unwrap(),
        version: 1,
        passage: 1,
    }
}

fn statement(claim: Claim, n: u32, value: u32) -> Record {
    Record {
        claim,
        citation: article(n),
        observed_ms: 10,
        published_ms: 10,
        origin: Origin::Primary {
            series: n,
            revision: 1,
        },
        value: Some(value),
    }
}

fn correction(first: &Record) -> Record {
    let mut corrected = first.clone();
    corrected.citation.version = 2;
    corrected.origin = Origin::Primary {
        series: 1,
        revision: 2,
    };
    corrected.published_ms = 20;
    corrected.observed_ms = 30;
    corrected.value = Some(800);
    corrected
}

#[test]
fn thirty_reports_keep_two_plans_and_the_original_estimate() {
    let first = statement(PLAN, 1, 1000);
    let second = statement(Claim { subject: 2, ..PLAN }, 2, 400);
    let mut records = vec![correction(&first), second.clone(), first.clone()];
    for n in 3..=32 {
        records.push(Record {
            citation: article(n),
            origin: Origin::Copy(first.citation.clone()),
            observed_ms: 40,
            ..first.clone()
        });
    }
    let book = Evidence::new(records).unwrap();
    assert_eq!(book.view(PLAN, 25).estimate(), Estimate::Reported(1000));
    let after = book.view(PLAN, 40);
    assert_eq!(after.records.len(), 32);
    assert_eq!(after.current.len(), 1);
    assert_eq!(after.current[0].citation.version, 2);
    assert_eq!(
        book.disjoint_plan_total(&[PLAN, second.claim], 40),
        Some(1200)
    );
    assert_eq!(
        book.view(
            Claim {
                measure: Measure::ExecutedCuts,
                ..PLAN
            },
            40
        )
        .estimate(),
        Estimate::Unknown
    );
}

#[test]
fn hundred_copies_and_duplicate_input_do_not_create_progress_or_independent_support() {
    let first = statement(PLAN, 1, 1000);
    let mut records = vec![first.clone(), first.clone()];
    for n in 2..=101 {
        records.push(Record {
            citation: article(n),
            origin: Origin::Copy(first.citation.clone()),
            ..first.clone()
        });
    }
    let book = Evidence::new(records).unwrap();
    let view = book.view(PLAN, 10);
    assert_eq!(view.records.len(), 101);
    assert_eq!(view.current, [&first]);
}

#[test]
fn same_subject_distinct_incidents_and_missing_years_stay_separate() {
    let start = Claim {
        measure: Measure::WaterCoverageBps,
        period: 2016,
        ..PLAN
    };
    let end = Claim {
        period: 2026,
        ..start
    };
    let district = Claim { region: 2, ..end };
    let another = Claim {
        occurrence: 2,
        ..PLAN
    };
    let book = Evidence::new(vec![
        statement(start, 1, 7000),
        statement(end, 2, 8500),
        statement(district, 3, 5000),
        statement(PLAN, 4, 1000),
        statement(another, 5, 20),
    ])
    .unwrap();
    for (key, value) in [
        (start, 7000),
        (end, 8500),
        (district, 5000),
        (PLAN, 1000),
        (another, 20),
    ] {
        assert_eq!(book.view(key, 10).estimate(), Estimate::Reported(value));
    }
    assert_eq!(
        book.view(
            Claim {
                period: 2020,
                ..start
            },
            10
        )
        .estimate(),
        Estimate::Unknown
    );
}

#[test]
fn disagreement_is_not_a_correction_and_withdrawal_never_revives_an_old_value() {
    let first = statement(PLAN, 1, 1000);
    let dissent = statement(PLAN, 2, 800);
    let mut withdrawal = correction(&first);
    withdrawal.value = None;
    let book = Evidence::new(vec![first.clone(), withdrawal.clone(), dissent]).unwrap();
    assert_eq!(book.view(PLAN, 10).estimate(), Estimate::Disputed);
    assert_eq!(book.view(PLAN, 30).estimate(), Estimate::Reported(800));
    let book = Evidence::new(vec![withdrawal, first]).unwrap();
    assert_eq!(book.view(PLAN, 30).estimate(), Estimate::Unknown);
}

#[test]
fn unverified_or_not_yet_seen_origin_cannot_supply_evidence() {
    let mut first = statement(PLAN, 1, 1000);
    first.observed_ms = 50;
    let mut copy = statement(PLAN, 2, 1000);
    copy.origin = Origin::Copy(first.citation.clone());
    let mut opaque = statement(PLAN, 3, 2000);
    opaque.origin = Origin::Unknown;
    let book = Evidence::new(vec![copy, opaque, first]).unwrap();
    assert_eq!(book.view(PLAN, 20).estimate(), Estimate::Unknown);
    assert_eq!(book.view(PLAN, 50).estimate(), Estimate::Reported(1000));
}

#[test]
fn reject_version_conflicts_and_invalid_percentages() {
    let first = statement(PLAN, 1, 1000);
    let mut conflicting = first.clone();
    conflicting.value = Some(999);
    assert!(matches!(
        Evidence::new(vec![first.clone(), conflicting.clone()]),
        Err(Error::Conflict)
    ));
    conflicting.citation = article(2);
    assert!(matches!(
        Evidence::new(vec![first, conflicting]),
        Err(Error::Conflict)
    ));
    let invalid = statement(
        Claim {
            measure: Measure::WaterCoverageBps,
            ..PLAN
        },
        1,
        10001,
    );
    assert!(matches!(Evidence::new(vec![invalid]), Err(Error::Invalid)));
}

#[test]
fn late_obsolete_revisions_do_not_rewind_the_series() {
    let mut late = statement(PLAN, 1, 1000);
    late.observed_ms = 40;
    let newer = correction(&late);
    let mut repeat = newer.clone();
    repeat.observed_ms = 50;
    let book = Evidence::new(vec![repeat, late, newer.clone()]).unwrap();
    assert!(book.view(PLAN, 29).records.is_empty());
    assert_eq!(book.view(PLAN, 30).records, [&newer]);
    let view = book.view(PLAN, 50);
    assert_eq!(view.records.len(), 2);
    assert_eq!(view.current, [&newer]);
}

#[test]
fn one_article_can_report_different_events_and_real_zero_is_known() {
    let a = statement(PLAN, 1, 0);
    let b = statement(
        Claim {
            occurrence: 2,
            ..PLAN
        },
        1,
        400,
    );
    let book = Evidence::new(vec![a.clone(), b.clone()]).unwrap();
    assert_eq!(book.view(a.claim, 10).estimate(), Estimate::Reported(0));
    assert_eq!(book.view(b.claim, 10).estimate(), Estimate::Reported(400));
    assert!(matches!(
        Evidence::new(vec![a; MAX_RECORDS + 1]),
        Err(Error::TooManyRecords)
    ));
}

#[test]
fn malformed_review_metadata_cannot_enter_the_snapshot() {
    let first = statement(PLAN, 1, 1000);
    for bad in [
        Record {
            published_ms: 11,
            ..first.clone()
        },
        Record {
            origin: Origin::Primary {
                series: 1,
                revision: 0,
            },
            ..first.clone()
        },
        Record {
            origin: Origin::Copy(first.citation.clone()),
            ..first.clone()
        },
        Record {
            claim: Claim { subject: 0, ..PLAN },
            ..first.clone()
        },
    ] {
        assert!(matches!(Evidence::new(vec![bad]), Err(Error::Invalid)));
    }
}

#[test]
fn reviewed_plan_total_rejects_duplicates_disputes_and_incomparable_inputs() {
    let a = statement(PLAN, 1, u32::MAX);
    let b = statement(Claim { subject: 2, ..PLAN }, 2, 400);
    let book = Evidence::new(vec![a.clone(), b.clone()]).unwrap();
    assert_eq!(
        book.disjoint_plan_total(&[a.claim, b.claim], 10),
        Some(u64::from(u32::MAX) + 400)
    );
    for pair in [
        [PLAN, PLAN],
        [
            PLAN,
            Claim {
                period: 2025,
                ..b.claim
            },
        ],
        [
            PLAN,
            Claim {
                measure: Measure::ExecutedCuts,
                ..b.claim
            },
        ],
        [
            PLAN,
            Claim {
                subject: 3,
                ..b.claim
            },
        ],
    ] {
        assert_eq!(book.disjoint_plan_total(&pair, 10), None);
    }
    let disputed = Evidence::new(vec![a, b.clone(), statement(PLAN, 3, 99)]).unwrap();
    assert_eq!(disputed.disjoint_plan_total(&[PLAN, b.claim], 10), None);
}
