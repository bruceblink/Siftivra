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

// Independent synthetic cases. The identifiers and dates have no source meaning.
fn debug_clues(body: &str, rules: &Rules) -> Vec<(String, Clue)> {
    let index = filter_passages(vec![report(1, body)]).unwrap();
    (0..index.passages.len())
        .flat_map(|n| extract(&index, n, rules).unwrap().clues)
        .map(|c| (body[c.bytes].to_owned(), c.value))
        .collect()
}

#[test]
fn debug_compact_notices_require_complete_scoped_tokens() {
    let rules = Rules {
        notices: vec![
            NoticeRule::compact("QX"),
            NoticeRule::compact("NR"),
            NoticeRule::compact("ab"),
            NoticeRule {
                prefix: "OLD".into(),
                numeric_parts: 2,
            },
        ],
        ..Rules::default()
    };
    let body = "公告 QX7a9, NR452; QX7a9. OLD-12-34 ab12c AB12c QXABC QX1234567890123 12345 xQX12 QX12_tail QX12-3 QX12/3 /QX12 QX12.3";
    let found = debug_clues(body, &rules);
    let notices: Vec<_> = found
        .iter()
        .filter(|(_, c)| *c == Clue::Notice)
        .map(|(s, _)| s.as_str())
        .collect();
    assert_eq!(notices, ["QX7a9", "NR452", "QX7a9", "OLD-12-34", "ab12c"]);
}

fn debug_time_rules() -> Rules {
    use siftivra_core::event_clues::{TimeCue, TimeRole};
    Rules {
        time_cues: vec![
            TimeCue {
                role: TimeRole::Occurrence,
                text: "happened".into(),
            },
            TimeCue {
                role: TimeRole::Publication,
                text: "released".into(),
            },
            TimeCue {
                role: TimeRole::Revision,
                text: "amended".into(),
            },
        ],
        ..Rules::default()
    }
}

#[test]
fn debug_structured_times_keep_precision_role_and_original_spans() {
    use siftivra_core::event_clues::TimeRole;
    let body = "happened 2031/04/09 08:15:23.125 UTC released 2031-04-09 10:15:23.125 +02:00 amended 2031/04/10 07:00:00 UT";
    let found = debug_clues(body, &debug_time_rules());
    let times: Vec<_> = found
        .iter()
        .filter_map(|(s, c)| match c {
            Clue::Time { role, value } => Some((s.as_str(), *role, value)),
            _ => None,
        })
        .collect();
    assert_eq!(times.len(), 3);
    assert_eq!(times[0].0, "2031/04/09 08:15:23.125 UTC");
    assert_eq!(times[1].0, "2031-04-09 10:15:23.125 +02:00");
    assert_eq!(times[2].0, "2031/04/10 07:00:00 UT");
    assert_eq!(
        (times[0].1, times[1].1, times[2].1),
        (
            TimeRole::Occurrence,
            TimeRole::Publication,
            TimeRole::Revision
        )
    );
    assert!(matches!(times[0].2, TimeValue::Instant(_)));
    assert_eq!(times[0].2, times[1].2);
}

#[test]
fn debug_structured_times_reject_incomplete_and_ambiguous_values() {
    let rules = debug_time_rules();
    for body in [
        "happened 2031/04/09",
        "happened 04/09/2031 08:15:00 UTC",
        "happened 2031-04-09 08:15",
        "happened 2031-04-09 08:15:00 PST",
        "happened 2031/02/30 08:15:00 UTC",
        "happened 2031-04-09 25:00:00 GMT",
        "happened 2031-04-09 08:15:00 +25:00",
        "happened 2031-04-09_extra",
        "happened 2031-04-09/extra",
        "happened 2031-04-09-extra",
        "happened 2031-04-09 08:15:00 UTC_extra",
        "happened 2031-04-09 08:15:00 UTC/extra",
        "happened 2031-04-09 08:15:00 UTC-extra",
        "happened 2031-04-09 08:15:00 UTC;bad",
        "happened released 2031-04-09 08:15:00 UTC",
        "happened amended 2031-04-09 08:15:00 UTC",
    ] {
        let found = debug_clues(body, &rules);
        assert!(
            !found.iter().any(|(_, c)| matches!(
                c,
                Clue::Time {
                    role: siftivra_core::event_clues::TimeRole::Occurrence,
                    ..
                }
            )),
            "{body}: {found:?}"
        );
    }
}

#[test]
fn debug_time_field_separators_do_not_enter_spans() {
    let body = "happened 2031-04-09 08:15:00 UTC; released 2031/04/09 08:15:00 UT, amended 2031-04-09 10:15:00+02:00.";
    let found = debug_clues(body, &debug_time_rules());
    let spans: Vec<_> = found.iter().map(|(s, _)| s.as_str()).collect();
    assert_eq!(
        spans,
        [
            "2031-04-09 08:15:00 UTC",
            "2031/04/09 08:15:00 UT",
            "2031-04-09 10:15:00+02:00"
        ]
    );
}

#[test]
fn debug_minute_precision_does_not_imply_zero_seconds() {
    let body = "happened 2031-04-09 08:15 UTC released 2031-04-09 08:15:00 UTC";
    let found = debug_clues(body, &debug_time_rules());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, "2031-04-09 08:15:00 UTC");
    assert!(matches!(
        found[0].1,
        Clue::Time {
            role: siftivra_core::event_clues::TimeRole::Publication,
            value: TimeValue::Instant(_)
        }
    ));
}
