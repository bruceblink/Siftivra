use siftivra_core::event_clues::{Kind, Literal, NoticeRule, Rules, TimeCue, TimeRole};
use siftivra_core::event_groups::{
    Grouping, Observation, PassageId, RelationKind, ReviewedRelation, SplitEdit, replay,
    resolve_relations,
};
use siftivra_core::local_filter::{Report, filter_passages};
use siftivra_core::vnext::CanonicalArticleUrl;
use std::collections::BTreeSet;

fn rules() -> Rules {
    Rules {
        literals: [
            (Kind::Subject, 1, "Acme"),
            (Kind::Subject, 2, "Other"),
            (Kind::Action, 3, "announced"),
            (Kind::Action, 4, "implemented"),
            (Kind::Region, 5, "Tokyo"),
            (Kind::Region, 6, "Osaka"),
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
        notices: ["H", "E"]
            .into_iter()
            .map(|prefix| NoticeRule {
                prefix: prefix.into(),
                numeric_parts: 1,
            })
            .collect(),
    }
}

fn report(source: u32, version: u32, body: &str) -> Report {
    Report {
        url: CanonicalArticleUrl::parse(&format!("https://example.test/{source}")).unwrap(),
        version,
        source,
        event_day: Some(1),
        complete: true,
        title: "Synthetic".into(),
        body: body.into(),
    }
}

fn observation(source: u32, first_seen_ms: u64, body: &str) -> Observation {
    Observation {
        report: report(source, 1, body),
        first_seen_ms,
    }
}

fn passage_ids(report: &Report) -> Vec<PassageId> {
    let index = filter_passages(vec![report.clone()]).unwrap();
    index
        .passages
        .iter()
        .map(|passage| PassageId {
            source: report.source,
            url: report.url.clone(),
            version: report.version,
            start: passage.bytes.start,
            end: passage.bytes.end,
        })
        .collect()
}

fn id(observation: &Observation) -> PassageId {
    let ids = passage_ids(&observation.report);
    assert_eq!(ids.len(), 1);
    ids.into_iter().next().unwrap()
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
        .map(|members| members.iter().cloned().collect())
        .collect()
}

const A: &str = "Acme announced Tokyo H-17 occurred 2026-01-01.";
const B: &str = "Acme announced Tokyo E-28 occurred 2026-01-01.";

#[test]
fn only_complete_unambiguous_signatures_group_and_bridges_stay_separate() {
    let observations = vec![
        observation(1, 10, A),
        observation(
            2,
            11,
            "Acme announced Tokyo H-17 occurred 2026-01-01. Copy.",
        ),
        observation(3, 12, B),
        observation(4, 13, "Acme announced Osaka H-17 occurred 2026-01-01."),
        observation(5, 14, "Acme announced Tokyo H-17 occurred 2026-02-01."),
        observation(6, 15, "Acme implemented Tokyo H-17 occurred 2026-01-01."),
        observation(7, 16, "Other announced Tokyo H-17 occurred 2026-01-01."),
        observation(8, 17, "Acme announced Tokyo H-17."),
        observation(9, 18, "Acme announced Tokyo H-17 occurred 2026-01-01. E-28"),
        observation(
            10,
            19,
            "Acme announced Tokyo H-17 occurred 2026-01-01 and occurred 2026-02-01.",
        ),
    ];
    let ids: Vec<_> = observations.iter().map(id).collect();
    let mut expected_groups = vec![vec![ids[0].clone(), ids[1].clone()]];
    expected_groups.extend(ids[2..].iter().cloned().map(|id| vec![id]));
    let expected = expected_groups
        .into_iter()
        .map(|g| g.into_iter().collect())
        .collect();
    let result = replay(&observations, &rules(), &[], 20).unwrap();
    assert_eq!(memberships(&result), expected);
    let reversed: Vec<_> = observations.into_iter().rev().collect();
    let again = replay(&reversed, &rules(), &[], 20).unwrap();
    assert_eq!(result.groups, again.groups);
    assert_eq!(result.first_seen, again.first_seen);
}

#[test]
fn multiline_roundup_and_same_paragraph_bridge_preserve_exact_passages() {
    let roundup = observation(3, 12, &format!("  {A}\n{B}\n{A} {B}"));
    let a = observation(1, 10, A);
    let copy = observation(2, 11, A);
    let b = observation(4, 13, B);
    let lines = passage_ids(&roundup.report);
    assert_eq!(lines.len(), 3);
    assert_eq!(&roundup.report.body[lines[0].start..lines[0].end], A);
    assert_eq!(&roundup.report.body[lines[1].start..lines[1].end], B);
    assert_eq!(
        &roundup.report.body[lines[2].start..lines[2].end],
        format!("{A} {B}")
    );
    let a_id = id(&a);
    let copy_id = id(&copy);
    let b_id = id(&b);
    let result = replay(&[roundup, a, copy, b], &rules(), &[], 20).unwrap();
    assert_eq!(
        memberships(&result),
        expected(&[
            &[a_id, copy_id, lines[0].clone()],
            &[b_id, lines[1].clone()],
            &[lines[2].clone()],
        ])
    );
}

#[test]
fn zoned_occurrences_compare_by_instant_and_keep_old_versions() {
    let first = observation(
        1,
        10,
        "Acme announced Tokyo H-17 occurred 2026-01-01T00:30:00+02:00.",
    );
    let second = observation(
        2,
        11,
        "Acme announced Tokyo H-17 occurred 2025-12-31T22:30:00Z.",
    );
    let mut revision = observation(
        1,
        30,
        "Acme announced Tokyo H-17 occurred 2026-01-01T00:30:00+02:00. Revised.",
    );
    revision.report.version = 2;
    let ids = [id(&first), id(&second), id(&revision)];
    let observations = [first, second, revision];
    let early = replay(&observations, &rules(), &[], 20).unwrap();
    assert_eq!(memberships(&early), expected(&[&ids[..2]]));
    assert!(!early.first_seen.contains_key(&ids[2]));
    let late = replay(&observations, &rules(), &[], 30).unwrap();
    assert_eq!(memberships(&late), expected(&[&ids]));
    assert_eq!(late.first_seen.get(&ids[0]), Some(&10));
    assert_eq!(late.first_seen.get(&ids[2]), Some(&30));
    assert_eq!(ids[0].url, ids[2].url);
    assert_ne!(ids[0].version, ids[2].version);
}

#[test]
fn ambiguous_aliases_and_incomplete_time_precision_never_confirm_a_group() {
    let mut ambiguous = rules();
    ambiguous.literals.push(Literal {
        kind: Kind::Subject,
        id: 9,
        text: "Acme".into(),
    });
    let observations = [observation(1, 10, A), observation(2, 11, A)];
    let ids = [id(&observations[0]), id(&observations[1])];
    let result = replay(&observations, &ambiguous, &[], 20).unwrap();
    assert_eq!(memberships(&result), expected(&[&ids[..1], &ids[1..]]));

    let observations = [
        observation(1, 10, "Acme announced Tokyo H-17 occurred 2026-01."),
        observation(2, 11, "Acme announced Tokyo H-17 occurred 2026-01."),
        observation(3, 12, A),
        observation(
            4,
            13,
            "Acme announced Tokyo H-17 occurred 2026-01-01T00:00:00Z.",
        ),
    ];
    let ids: Vec<_> = observations.iter().map(id).collect();
    let result = replay(&observations, &rules(), &[], 20).unwrap();
    assert_eq!(
        memberships(&result),
        expected(&[&ids[..1], &ids[1..2], &ids[2..3], &ids[3..]])
    );
}

#[test]
fn split_and_undo_replay_without_future_edits_or_new_source_bridging() {
    let observations = vec![
        observation(1, 10, A),
        observation(2, 11, A),
        observation(3, 12, A),
        observation(4, 30, A),
    ];
    let ids: Vec<_> = observations.iter().map(id).collect();
    let edits = vec![
        SplitEdit {
            left: ids[1].clone(),
            right: ids[2].clone(),
            effective_ms: 20,
            separated: true,
        },
        SplitEdit {
            left: ids[1].clone(),
            right: ids[2].clone(),
            effective_ms: 40,
            separated: false,
        },
    ];
    let before = replay(&observations, &rules(), &edits, 15).unwrap();
    assert_eq!(memberships(&before), expected(&[&ids[..3]]));
    let split = replay(&observations, &rules(), &edits, 25).unwrap();
    assert_eq!(memberships(&split), expected(&[&ids[..2], &ids[2..3]]));
    let fresh = replay(&observations, &rules(), &edits, 35).unwrap();
    assert_eq!(
        memberships(&fresh),
        expected(&[
            &[ids[0].clone(), ids[1].clone(), ids[3].clone()],
            &ids[2..3]
        ])
    );
    assert!(
        !memberships(&fresh)
            .iter()
            .any(|group| { group.contains(&ids[1]) && group.contains(&ids[2]) })
    );
    assert!(fresh.first_seen.contains_key(&ids[3]));
    let undo = replay(&observations, &rules(), &edits, 40).unwrap();
    assert_eq!(memberships(&undo), expected(&[&ids]));
    let reversed: Vec<_> = observations.into_iter().rev().collect();
    let reversed_edits: Vec<_> = edits.into_iter().rev().collect();
    let again = replay(&reversed, &rules(), &reversed_edits, 35).unwrap();
    assert_eq!(fresh.groups, again.groups);
    assert_eq!(fresh.first_seen, again.first_seen);
}

fn relation(
    from: &PassageId,
    to: &PassageId,
    kind: RelationKind,
    observed_ms: u64,
) -> ReviewedRelation {
    ReviewedRelation {
        from: from.clone(),
        to: to.clone(),
        evidence: from.clone(),
        observed_ms,
        kind,
        rule_version: 1,
    }
}

#[test]
fn followup_requires_explicit_evidence_and_points_from_new_to_prior() {
    let prior = observation(1, 10, A);
    let followup = observation(2, 20, "Acme implemented Tokyo E-28 occurred 2026-02-01.");
    let old = id(&prior);
    let new = id(&followup);
    let grouping = replay(&[prior, followup], &rules(), &[], 30).unwrap();
    assert_eq!(
        memberships(&grouping),
        expected(&[std::slice::from_ref(&old), std::slice::from_ref(&new)])
    );
    assert!(resolve_relations(&grouping, &[]).unwrap().is_empty());
    let reviewed = relation(&new, &old, RelationKind::FollowUp, 25);
    let resolved = resolve_relations(&grouping, &[reviewed]).unwrap();
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].from, new);
    assert_eq!(resolved[0].to, old);
    assert_eq!(resolved[0].evidence, resolved[0].from);
    assert!(
        resolve_relations(
            &grouping,
            &[relation(&new, &new, RelationKind::FollowUp, 25)]
        )
        .is_err()
    );
}

#[test]
fn relation_reviews_respect_both_cutoff_and_evidence_visibility() {
    let observations = [
        observation(1, 10, A),
        observation(2, 20, B),
        observation(3, 30, "Other announced Osaka H-42 occurred 2026-03-01."),
    ];
    let ids: Vec<_> = observations.iter().map(id).collect();
    let future = relation(&ids[2], &ids[0], RelationKind::FollowUp, 35);
    let early = replay(&observations, &rules(), &[], 25).unwrap();
    assert!(
        resolve_relations(&early, std::slice::from_ref(&future))
            .unwrap()
            .is_empty()
    );
    let late = replay(&observations, &rules(), &[], 40).unwrap();
    assert_eq!(resolve_relations(&late, &[future]).unwrap().len(), 1);
    let mut premature = relation(&ids[1], &ids[0], RelationKind::Response, 25);
    premature.evidence = ids[2].clone();
    assert!(resolve_relations(&late, &[premature]).is_err());
}

#[test]
fn relationships_reject_cycles_between_groups_even_with_different_passage_endpoints() {
    let observations = [
        observation(1, 20, A),
        observation(2, 10, A),
        observation(3, 10, B),
        observation(4, 20, B),
    ];
    let ids: Vec<_> = observations.iter().map(id).collect();
    let grouping = replay(&observations, &rules(), &[], 30).unwrap();
    assert_eq!(memberships(&grouping), expected(&[&ids[..2], &ids[2..]]));
    let a_to_b = relation(&ids[0], &ids[2], RelationKind::Response, 25);
    let b_to_a = relation(&ids[3], &ids[1], RelationKind::Implementation, 25);
    assert_eq!(
        resolve_relations(&grouping, std::slice::from_ref(&a_to_b))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        resolve_relations(&grouping, std::slice::from_ref(&b_to_a))
            .unwrap()
            .len(),
        1
    );
    assert!(resolve_relations(&grouping, &[a_to_b, b_to_a]).is_err());
}

#[test]
fn corrections_and_withdrawals_reference_exact_versions_without_rewriting_history() {
    let original = observation(1, 10, A);
    let mut revision = observation(
        1,
        20,
        "Acme announced Tokyo H-17 occurred 2026-01-01. Corrected.",
    );
    revision.report.version = 2;
    let mut withdrawal = observation(
        1,
        30,
        "Acme announced Tokyo H-17 occurred 2026-01-01. Withdrawn.",
    );
    withdrawal.report.version = 3;
    let old = id(&original);
    let corrected = id(&revision);
    let withdrawn = id(&withdrawal);
    let observations = [original, revision, withdrawal];
    let early = replay(&observations, &rules(), &[], 15).unwrap();
    assert_eq!(memberships(&early), expected(&[std::slice::from_ref(&old)]));
    assert!(!early.first_seen.contains_key(&corrected));
    let middle = replay(&observations, &rules(), &[], 25).unwrap();
    assert_eq!(
        memberships(&middle),
        expected(&[&[old.clone(), corrected.clone()]])
    );
    let correction = relation(&corrected, &old, RelationKind::Correction, 22);
    assert_eq!(resolve_relations(&middle, &[correction]).unwrap().len(), 1);
    let late = replay(&observations, &rules(), &[], 40).unwrap();
    let withdrawal = relation(&withdrawn, &corrected, RelationKind::Withdrawal, 35);
    let resolved = resolve_relations(&late, &[withdrawal]).unwrap();
    assert_eq!(resolved[0].from, withdrawn);
    assert_eq!(resolved[0].to, corrected);
    assert!(late.first_seen.contains_key(&old));
    assert!(
        resolve_relations(
            &late,
            &[relation(&old, &corrected, RelationKind::Correction, 35)]
        )
        .is_err()
    );
    assert!(
        resolve_relations(
            &late,
            &[relation(
                &corrected,
                &withdrawn,
                RelationKind::Withdrawal,
                35
            )]
        )
        .is_err()
    );
}
