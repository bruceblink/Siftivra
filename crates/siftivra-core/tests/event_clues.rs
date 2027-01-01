use siftivra_core::event_clues::{Clue, Kind, Literal, NoticeRule, Rules, TimeValue, extract};
use siftivra_core::local_filter::{Report, filter_passages};
use siftivra_core::vnext::CanonicalArticleUrl;

fn report(source: u32, body: &str) -> Report {
    Report {
        url: CanonicalArticleUrl::parse(&format!("https://example.test/{source}")).unwrap(),
        version: source,
        source,
        event_day: Some(1),
        complete: true,
        title: "Synthetic".into(),
        body: body.into(),
    }
}

fn rules() -> Rules {
    Rules {
        literals: vec![
            Literal {
                kind: Kind::Subject,
                id: 1,
                text: "甲公司".into(),
            },
            Literal {
                kind: Kind::Subject,
                id: 2,
                text: "甲公司".into(),
            },
            Literal {
                kind: Kind::Action,
                id: 3,
                text: "宣布".into(),
            },
            Literal {
                kind: Kind::Region,
                id: 4,
                text: "东京".into(),
            },
            Literal {
                kind: Kind::Subject,
                id: 5,
                text: "Acme".into(),
            },
        ],
        time_cues: vec![],
        notices: ["H", "E", "W", "USDL"]
            .into_iter()
            .map(|prefix| NoticeRule {
                prefix: prefix.into(),
                numeric_parts: if prefix == "USDL" { 2 } else { 1 },
            })
            .collect(),
    }
}

#[test]
fn traces_each_copy_and_keeps_ambiguous_names_and_passages() {
    let body = "  甲公司在东京宣布 H-17。\n甲公司宣布 E-28。 AcmeX Acme W-42 USDL-26-0020";
    let index = filter_passages(vec![report(2, body), report(1, body)]).unwrap();
    let clues = (0..index.passages.len())
        .map(|n| extract(&index, n, &rules()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(clues.len(), 2);
    assert_eq!(clues[0].origins.len(), 2);
    assert_eq!(clues[0].origins[1].version, 2);
    assert_eq!(&body[clues[0].clues[0].bytes.clone()], "甲公司");
    assert!(
        matches!(&clues[0].clues[0].value, Clue::Literal { kind: Kind::Subject, ids } if ids == &[1, 2])
    );
    let values: Vec<_> = clues
        .iter()
        .flat_map(|p| &p.clues)
        .filter_map(|c| match &c.value {
            Clue::Notice => Some(&body[c.bytes.clone()]),
            _ => None,
        })
        .collect();
    assert_eq!(values, ["H-17", "E-28", "W-42", "USDL-26-0020"]);
    assert_eq!(
        clues[1]
            .clues
            .iter()
            .filter(
                |c| matches!(&c.value, Clue::Literal { kind: Kind::Subject, ids } if ids == &[5])
            )
            .count(),
        1
    );
}

#[test]
fn time_roles_are_explicit_and_instants_compare_across_midnight() {
    use siftivra_core::event_clues::{TimeCue, TimeRole};
    let mut rules = rules();
    rules.time_cues = vec![
        TimeCue {
            role: TimeRole::Occurrence,
            text: "occurred".into(),
        },
        TimeCue {
            role: TimeRole::Publication,
            text: "published".into(),
        },
        TimeCue {
            role: TimeRole::Revision,
            text: "revised".into(),
        },
        TimeCue {
            role: TimeRole::StatisticalPeriod,
            text: "period".into(),
        },
    ];
    let body = "occurred 2026-01-01T00:30:00+02:00 published 2025-12-31T22:30:00Z revised 2026-02-28 period 2025-12\noccurred 2026-01-01Tbroken published 2026-04-01 revised 2026-02-30";
    let index = filter_passages(vec![report(1, body)]).unwrap();
    let result = (0..index.passages.len())
        .map(|n| extract(&index, n, &rules).unwrap())
        .collect::<Vec<_>>();
    let times: Vec<_> = result
        .iter()
        .flat_map(|p| &p.clues)
        .filter_map(|c| match &c.value {
            Clue::Time { role, value } => Some((*role, value.clone(), &body[c.bytes.clone()])),
            _ => None,
        })
        .collect();
    assert_eq!(times.len(), 5);
    assert_eq!(
        times.iter().map(|t| t.0).collect::<Vec<_>>(),
        [
            TimeRole::Occurrence,
            TimeRole::Publication,
            TimeRole::Revision,
            TimeRole::StatisticalPeriod,
            TimeRole::Publication
        ]
    );
    assert_eq!(times[0].1, times[1].1);
    assert!(matches!(times[0].1, TimeValue::Instant(_)));
    assert!(matches!(times[2].1, TimeValue::Day(_)));
    assert!(matches!(times[3].1, TimeValue::Month(2025, 12)));
    assert!(matches!(times[4].1, TimeValue::Day(_)));
}

#[test]
fn rejects_unzoned_and_malformed_timestamps_and_limits() {
    use siftivra_core::event_clues::{Error, MAX_CLUES_PER_PASSAGE, MAX_RULES, TimeCue, TimeRole};
    let mut rules = rules();
    rules.time_cues.push(TimeCue {
        role: TimeRole::Occurrence,
        text: "at".into(),
    });
    rules.time_cues.push(TimeCue {
        role: TimeRole::Occurrence,
        text: "发生于".into(),
    });
    let index = filter_passages(vec![report(
        1,
        "at 2026-01-01T12:00:00 at 2026-01-01 12:00 at 2026-01-01Tbad at 2026/02/01 at 2026_bad 发生于2026年6月3日",
    )])
    .unwrap();
    assert!(extract(&index, 0, &rules).unwrap().clues.is_empty());
    assert_eq!(extract(&index, 1, &rules), Err(Error::InvalidIndex));
    rules.literals = vec![
        Literal {
            kind: Kind::Subject,
            id: 1,
            text: "x".into()
        };
        MAX_RULES + 1
    ];
    assert_eq!(extract(&index, 0, &rules), Err(Error::TooMany));
    rules.literals.truncate(1);
    let body = "x ".repeat(MAX_CLUES_PER_PASSAGE + 1);
    let index = filter_passages(vec![report(1, &body)]).unwrap();
    assert_eq!(extract(&index, 0, &rules), Err(Error::TooMany));
    rules.literals[0].text.clear();
    assert_eq!(extract(&index, 0, &rules), Err(Error::InvalidRules));
}

#[test]
fn notices_require_scoped_prefixes_and_sentence_punctuation_is_allowed() {
    use siftivra_core::event_clues::{TimeCue, TimeRole};
    let index = filter_passages(vec![report(
        1,
        "Vitamin E-28. Notice H-17. occurred 2026-01-01.",
    )])
    .unwrap();
    let rules = Rules {
        time_cues: vec![TimeCue {
            role: TimeRole::Occurrence,
            text: "occurred".into(),
        }],
        ..Rules::default()
    };
    let found = extract(&index, 0, &rules).unwrap();
    assert_eq!(found.clues.len(), 1);
    assert!(matches!(
        found.clues[0].value,
        Clue::Time {
            value: TimeValue::Day(_),
            ..
        }
    ));
}

#[test]
fn frozen_multilingual_and_bls_passages_remain_source_locatable() {
    use siftivra_core::event_clues::{TimeCue, TimeRole};
    let mut rules = rules();
    for text in ["青岚水务局", "青嵐水道局", "Azure Water Bureau"] {
        rules.literals.push(Literal {
            kind: Kind::Subject,
            id: 42,
            text: text.into(),
        });
    }
    rules.time_cues.push(TimeCue {
        role: TimeRole::StatisticalPeriod,
        text: "employment for".into(),
    });
    let samples = [
        include_str!("fixtures/synthetic_e1/water_zh.txt"),
        include_str!("fixtures/synthetic_e1/water_ja.txt"),
        include_str!("fixtures/synthetic_e1/water_en.txt"),
        include_str!("fixtures/bls/empsit_02112026.txt"),
    ];
    for (sample, body) in samples.into_iter().enumerate() {
        let index = filter_passages(vec![report(1, body)]).unwrap();
        let mut subject = false;
        let mut notice = false;
        let mut period = false;
        for (n, passage) in index.passages.iter().enumerate() {
            let found = extract(&index, n, &rules).unwrap();
            assert_eq!(found.bytes, passage.bytes);
            assert_eq!(found.origins[0].source, 1);
            for clue in found.clues {
                subject |= matches!(&clue.value, Clue::Literal { kind: Kind::Subject, ids } if ids == &[42]);
                notice |= matches!(clue.value, Clue::Notice) && &body[clue.bytes.clone()] == "W-42";
                period |= matches!(
                    clue.value,
                    Clue::Time {
                        role: TimeRole::StatisticalPeriod,
                        value: TimeValue::Year(2025)
                    }
                );
                assert!(body.get(clue.bytes.clone()).is_some());
                assert!(
                    clue.bytes.start >= passage.bytes.start && clue.bytes.end <= passage.bytes.end
                );
            }
        }
        if sample < 3 {
            assert!(subject);
        }
        if sample < 2 {
            assert!(notice);
        }
        if sample == 3 {
            assert!(period);
        }
    }
}
