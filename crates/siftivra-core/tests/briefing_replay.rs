//! Synthetic local replay. IDs describe reviewed events, never headline matches.
use siftivra_core::briefing::*;
use siftivra_core::evidence::{Citation, Claim, Measure, Origin, Record};
use siftivra_core::vnext::CanonicalArticleUrl;

const PLAN: Claim = Claim {
    subject: 1,
    region: 1,
    occurrence: 1,
    period: 1,
    measure: Measure::PlannedCuts,
};

fn citation(id: u32, version: u32) -> Citation {
    Citation {
        url: CanonicalArticleUrl::parse(&format!("https://example.test/report/{id}")).unwrap(),
        version,
        passage: 1,
    }
}

fn source(id: u32, version: u32, time: u64) -> SourceText {
    SourceText {
        citation: citation(id, version),
        source: format!("Source {id}"),
        excerpt: format!("Synthetic source {id}, version {version}"),
        content_kind: SourceContentKind::AuthorizedExcerpt,
        visible_ms: time,
    }
}

fn primary(claim: Claim, id: u32, version: u32, time: u64, value: Option<u32>) -> Record {
    Record {
        claim,
        citation: citation(id, version),
        observed_ms: time,
        published_ms: time,
        origin: Origin::Primary {
            series: id,
            revision: version,
        },
        value,
    }
}

fn update(node: u64, version: u32, time: u64, kind: UpdateKind, claim: Claim) -> Update {
    Update {
        node,
        version,
        occurred_ms: time,
        visible_ms: time,
        kind,
        text: format!("Reviewed statement {node}/{version}"),
        limitation: "Execution is not known.".into(),
        links: Vec::new(),
        claim: Some(claim),
    }
}

fn event(id: u64, updates: Vec<Update>) -> Event {
    Event {
        id,
        title: "Same headline".into(),
        region: "Region A".into(),
        topic: "Employment".into(),
        importance: 5,
        lane: Lane::Change,
        updates,
        series: Vec::new(),
    }
}

fn coverage(state: CoverageState, time: u64, succeeded: u32, failed: u32, denied: u32) -> Coverage {
    Coverage {
        observed_ms: time,
        state,
        scope: "Synthetic sources".into(),
        sources_total: 4,
        sources_succeeded: succeeded,
        sources_failed: failed,
        sources_denied: denied,
        last_success_ms: (succeeded > 0).then_some(time),
        period_start_ms: None,
        period_end_ms: Some(time),
    }
}

#[test]
fn copies_do_not_create_updates_or_evidence_and_distinct_events_do_not_merge() {
    let other = Claim {
        occurrence: 2,
        ..PLAN
    };
    let mut records = vec![
        primary(PLAN, 1, 1, 10, Some(1000)),
        primary(other, 2, 1, 15, Some(400)),
    ];
    let mut sources = vec![source(1, 1, 10), source(2, 1, 15)];
    for id in 3..=102 {
        sources.push(source(id, 1, 11));
        records.push(Record {
            claim: PLAN,
            citation: citation(id, 1),
            observed_ms: 11,
            published_ms: 11,
            origin: Origin::Copy(citation(1, 1)),
            value: Some(1000),
        });
    }
    let events = vec![
        event(1, vec![update(1, 1, 10, UpdateKind::Planned, PLAN)]),
        event(2, vec![update(1, 1, 15, UpdateKind::Planned, other)]),
    ];
    let snapshot = Snapshot::new(events, records, sources, vec![]).unwrap();
    let mut reader = Reader::default();
    assert!(reader.follow(1));
    let key = UpdateKey {
        event: 1,
        node: 1,
        version: 1,
    };
    assert!(snapshot.mark_seen(&mut reader, key, 10));
    let public = snapshot.overview(15, 50);
    assert_eq!(public.changes.len(), 2);
    let card = public.changes.iter().find(|c| c.id == 1).unwrap();
    assert_eq!(card.update.estimate, EstimateView::Reported(1000));
    assert_eq!(
        card.update
            .evidence
            .iter()
            .filter(|e| e.role == EvidenceRole::Supports)
            .count(),
        1
    );
    assert_eq!(
        card.update
            .evidence
            .iter()
            .filter(|e| e.role == EvidenceRole::Copy)
            .count(),
        100
    );
    let followed = snapshot.following(&reader, 15, 50);
    assert_eq!(followed.len(), 1);
    assert_eq!(followed[0].unseen, 0);
    assert_eq!(snapshot.detail(1, &reader, 15).unwrap().timeline.len(), 1);
}

#[test]
fn dissent_correction_withdrawal_and_seen_versions_replay_at_their_cutoffs() {
    let records = vec![
        primary(PLAN, 1, 1, 10, Some(1000)),
        primary(PLAN, 2, 1, 20, Some(900)),
        primary(PLAN, 1, 2, 30, Some(800)),
        primary(PLAN, 2, 2, 40, None),
    ];
    let sources = vec![
        source(1, 1, 10),
        source(2, 1, 20),
        source(1, 2, 30),
        source(2, 2, 40),
    ];
    let mut dissent = update(2, 1, 20, UpdateKind::Context, PLAN);
    dissent.links.push(Link {
        citation: citation(2, 1),
        role: EvidenceRole::Contradicts,
    });
    let events = vec![event(
        1,
        vec![
            update(1, 1, 10, UpdateKind::Planned, PLAN),
            dissent,
            update(3, 1, 30, UpdateKind::Correction, PLAN),
            update(4, 1, 40, UpdateKind::Withdrawal, PLAN),
        ],
    )];
    let snapshot = Snapshot::new(events, records, sources, vec![]).unwrap();
    let mut reader = Reader::default();
    reader.follow(1);
    let first = UpdateKey {
        event: 1,
        node: 1,
        version: 1,
    };
    assert!(!snapshot.mark_seen(&mut reader, first, 9));
    assert!(snapshot.mark_seen(&mut reader, first, 10));
    let disputed = snapshot.detail(1, &reader, 20).unwrap();
    assert_eq!(disputed.card.update.estimate, EstimateView::Disputed);
    assert!(
        disputed
            .card
            .update
            .evidence
            .iter()
            .any(|e| e.role == EvidenceRole::Contradicts)
    );
    assert_eq!(snapshot.overview(29, 5).corrections.len(), 0);
    assert_eq!(snapshot.overview(30, 5).corrections.len(), 1);
    assert_eq!(
        snapshot
            .detail(1, &reader, 30)
            .unwrap()
            .card
            .update
            .estimate,
        EstimateView::Disputed
    );
    let detail = snapshot.detail(1, &reader, 40).unwrap();
    assert_eq!(detail.card.update.estimate, EstimateView::Reported(800));
    assert!(
        detail
            .card
            .update
            .evidence
            .iter()
            .any(|e| e.role == EvidenceRole::Historical)
    );
    assert!(
        detail
            .card
            .update
            .evidence
            .iter()
            .any(|e| e.role == EvidenceRole::Withdrawn)
    );
    assert!(!detail.card.update.seen);
    assert_eq!(snapshot.following(&reader, 40, 5)[0].unseen, 3);
    assert!(snapshot.mark_seen(&mut reader, detail.card.update.key, 40));
    assert_eq!(snapshot.following(&reader, 40, 5)[0].unseen, 2);
    assert!(snapshot.source(&citation(2, 2), 39).is_none());
}

#[test]
fn reader_state_is_explicit_scoped_and_public_overview_is_independent() {
    let events = vec![
        event(1, vec![update(1, 1, 10, UpdateKind::Planned, PLAN)]),
        event(
            2,
            vec![update(
                1,
                1,
                20,
                UpdateKind::Correction,
                Claim {
                    occurrence: 2,
                    ..PLAN
                },
            )],
        ),
    ];
    let second = Claim {
        occurrence: 2,
        ..PLAN
    };
    let snapshot = Snapshot::new(
        events,
        vec![
            primary(PLAN, 1, 1, 10, Some(1000)),
            primary(second, 2, 1, 20, Some(400)),
        ],
        vec![source(1, 1, 10), source(2, 1, 20)],
        vec![],
    )
    .unwrap();
    let mut a = Reader::default();
    let mut b = Reader::default();
    a.follow(1);
    b.follow(2);
    let _opened_title = snapshot.detail(1, &a, 20).unwrap();
    assert_eq!(snapshot.following(&a, 20, 5)[0].unseen, 1);
    assert_eq!(snapshot.following(&b, 20, 5)[0].id, 2);
    assert_eq!(snapshot.overview(20, 5).changes.len(), 1);
    assert_eq!(snapshot.overview(20, 5).corrections.len(), 1);
    let key = UpdateKey {
        event: 1,
        node: 1,
        version: 1,
    };
    assert!(snapshot.mark_seen(&mut a, key, 20));
    assert!(!snapshot.mark_seen(&mut b, UpdateKey { event: 2, ..key }, 10));
    assert!(a.pause(1));
    let mut restored = Reader::from_state(a.state()).unwrap();
    assert_eq!(
        snapshot.following(&restored, 20, 5)[0].follow_state,
        Some(FollowState::Paused)
    );
    assert!(restored.follow(1));
    assert_eq!(snapshot.following(&restored, 20, 5)[0].unseen, 0);
    restored.set_personalization(false);
    assert!(snapshot.following(&restored, 20, 5).is_empty());
    assert_eq!(snapshot.overview(20, 5).corrections.len(), 1);
    assert!(restored.unfollow(1));
}

#[test]
fn chart_revisions_and_missing_periods_do_not_interpolate_or_reuse_old_values() {
    let mut trend = event(
        1,
        vec![
            update(1, 1, 10, UpdateKind::Context, PLAN),
            update(2, 1, 20, UpdateKind::Correction, PLAN),
            update(3, 1, 30, UpdateKind::Withdrawal, PLAN),
        ],
    );
    trend.lane = Lane::Trend;
    trend.series.push(Series {
        id: 1,
        label: "Coverage".into(),
        unit: "people".into(),
        definition: "Reviewed population".into(),
        region: "Region A".into(),
        points: vec![
            SeriesPoint {
                at_ms: 1,
                visible_ms: 10,
                revision: 1,
                numerator: Some(70),
                denominator: Some(100),
                citation: citation(1, 1),
            },
            SeriesPoint {
                at_ms: 1,
                visible_ms: 20,
                revision: 2,
                numerator: Some(85),
                denominator: Some(100),
                citation: citation(1, 2),
            },
            SeriesPoint {
                at_ms: 9,
                visible_ms: 30,
                revision: 1,
                numerator: None,
                denominator: None,
                citation: citation(1, 3),
            },
        ],
    });
    let snapshot = Snapshot::new(
        vec![trend],
        vec![primary(PLAN, 1, 1, 10, Some(1))],
        vec![source(1, 1, 10), source(1, 2, 20), source(1, 3, 30)],
        vec![],
    )
    .unwrap();
    let reader = Reader::default();
    let old = snapshot.detail(1, &reader, 10).unwrap();
    assert_eq!(
        old.series[0].points[0].value.as_ref().unwrap().numerator,
        70
    );
    let revised = snapshot.detail(1, &reader, 20).unwrap();
    assert_eq!(
        revised.series[0].points[0]
            .value
            .as_ref()
            .unwrap()
            .numerator,
        85
    );
    assert_eq!(revised.series[0].history.len(), 1);
    let final_view = snapshot.detail(1, &reader, 30).unwrap();
    assert_eq!(final_view.series[0].points.len(), 2);
    assert!(final_view.series[0].points[1].value.is_none());
    assert!(final_view.card.comparison.is_none());
}

#[test]
fn coverage_states_and_history_are_not_inferred_from_article_counts() {
    let states = vec![
        coverage(CoverageState::Fresh, 10, 4, 0, 0),
        coverage(CoverageState::Partial, 20, 2, 2, 0),
        coverage(CoverageState::Offline, 30, 0, 0, 0),
        coverage(CoverageState::Unavailable, 40, 0, 4, 0),
        coverage(CoverageState::Empty, 50, 4, 0, 0),
        coverage(CoverageState::Permission, 60, 0, 0, 4),
        coverage(CoverageState::Stale, 70, 2, 1, 0),
    ];
    let snapshot = Snapshot::new(vec![], vec![], vec![], states).unwrap();
    assert!(snapshot.overview(9, 5).coverage.is_none());
    for (time, state) in [
        (10, CoverageState::Fresh),
        (20, CoverageState::Partial),
        (30, CoverageState::Offline),
        (40, CoverageState::Unavailable),
        (50, CoverageState::Empty),
        (60, CoverageState::Permission),
        (70, CoverageState::Stale),
    ] {
        let c = snapshot.overview(time, 5).coverage.unwrap();
        assert_eq!(c.state, state);
        assert_eq!(c.sources_total, 4);
    }
    assert_eq!(snapshot.overview(20, 5).coverage.unwrap().sources_failed, 2);
}

#[test]
fn revised_node_is_unseen_after_restore_and_duplicate_import_is_idempotent() {
    let first = primary(PLAN, 1, 1, 10, Some(1000));
    let mut duplicate = first.clone();
    duplicate.observed_ms = 50;
    let corrected = primary(PLAN, 1, 2, 20, Some(800));
    let snapshot = Snapshot::new(
        vec![event(
            1,
            vec![
                update(1, 1, 10, UpdateKind::Planned, PLAN),
                update(1, 2, 20, UpdateKind::Correction, PLAN),
            ],
        )],
        vec![duplicate, corrected, first],
        vec![source(1, 1, 10), source(1, 2, 20)],
        vec![],
    )
    .unwrap();
    let mut reader = Reader::default();
    reader.follow(1);
    assert!(snapshot.mark_seen(
        &mut reader,
        UpdateKey {
            event: 1,
            node: 1,
            version: 1
        },
        10
    ));
    let restored = Reader::from_state(reader.state()).unwrap();
    assert_eq!(snapshot.following(&restored, 10, 5)[0].unseen, 0);
    assert_eq!(snapshot.following(&restored, 20, 5)[0].unseen, 1);
    assert_eq!(snapshot.detail(1, &restored, 50).unwrap().timeline.len(), 2);
}

#[test]
fn reject_future_evidence_invalid_charts_and_conflicting_versions() {
    let early = event(1, vec![update(1, 1, 10, UpdateKind::Planned, PLAN)]);
    assert!(matches!(
        Snapshot::new(
            vec![early.clone()],
            vec![primary(PLAN, 1, 1, 20, Some(1000))],
            vec![source(1, 1, 20)],
            vec![],
        ),
        Err(Error::Invalid)
    ));
    let mut conflict = early.clone();
    conflict
        .updates
        .push(update(1, 1, 10, UpdateKind::Correction, PLAN));
    assert!(matches!(
        Snapshot::new(
            vec![conflict],
            vec![primary(PLAN, 1, 1, 10, Some(1000))],
            vec![source(1, 1, 10)],
            vec![],
        ),
        Err(Error::Conflict)
    ));
    let mut chart = early;
    chart.series.push(Series {
        id: 1,
        label: "Share".into(),
        unit: "people".into(),
        definition: "Test".into(),
        region: "Region A".into(),
        points: vec![SeriesPoint {
            at_ms: 1,
            visible_ms: 10,
            revision: 1,
            numerator: Some(101),
            denominator: Some(100),
            citation: citation(1, 1),
        }],
    });
    let records = vec![primary(PLAN, 1, 1, 10, Some(1000))];
    let sources = vec![source(1, 1, 10)];
    assert!(matches!(
        Snapshot::new(
            vec![chart.clone()],
            records.clone(),
            sources.clone(),
            vec![]
        ),
        Err(Error::Invalid)
    ));
    chart.series[0].points[0].numerator = Some(80);
    chart.series[0].points[0].visible_ms = 11;
    assert!(matches!(
        Snapshot::new(vec![chart], records, sources, vec![]),
        Err(Error::Invalid)
    ));
}

#[test]
fn excessive_expanded_evidence_is_rejected_before_rendering() {
    let mut records = vec![primary(PLAN, 1, 1, 10, Some(1000))];
    let mut sources = vec![source(1, 1, 10)];
    for id in 2..=101 {
        sources.push(source(id, 1, 10));
        records.push(Record {
            claim: PLAN,
            citation: citation(id, 1),
            observed_ms: 10,
            published_ms: 10,
            origin: Origin::Copy(citation(1, 1)),
            value: Some(1000),
        });
    }
    let updates = (1..=100)
        .map(|node| update(node, 1, 10, UpdateKind::Context, PLAN))
        .collect();
    assert!(matches!(
        Snapshot::new(vec![event(1, updates)], records, sources, vec![]),
        Err(Error::TooMany)
    ));
}

#[test]
fn zero_feedback_keeps_counterevidence_ahead_of_copies_and_surfaces_next_day_revision() {
    let tomorrow = 172_800_010;
    let other = Claim {
        occurrence: 2,
        ..PLAN
    };
    let mut records = vec![
        primary(PLAN, 1, 1, 86_400_010, Some(1000)),
        primary(other, 2, 1, 1, Some(400)),
        primary(PLAN, 1, 2, tomorrow, Some(900)),
    ];
    let mut sources = vec![
        source(1, 1, 86_400_010),
        source(2, 1, 1),
        source(1, 2, tomorrow),
    ];
    // 100 plain copies and a mixed article whose second passage adds evidence.
    for id in 3..=103 {
        sources.push(source(id, 1, 86_400_011));
        records.push(Record {
            origin: Origin::Copy(citation(1, 1)),
            ..primary(PLAN, id, 1, 86_400_011, Some(1000))
        });
    }
    let mut counter = primary(PLAN, 103, 1, 86_400_011, Some(900));
    counter.citation.passage = 2;
    sources.push(SourceText {
        citation: counter.citation.clone(),
        excerpt: "Independent counterevidence".into(),
        ..source(103, 1, 86_400_011)
    });
    let mut dissent = update(2, 1, 86_400_011, UpdateKind::Context, PLAN);
    dissent.links.push(Link {
        citation: counter.citation.clone(),
        role: EvidenceRole::Contradicts,
    });
    records.push(counter);
    let events = vec![
        event(
            1,
            vec![
                update(1, 1, 86_400_010, UpdateKind::Planned, PLAN),
                dissent,
                update(3, 1, tomorrow, UpdateKind::Correction, PLAN),
            ],
        ),
        event(2, vec![update(1, 1, 1, UpdateKind::Planned, other)]),
    ];
    let snapshot = Snapshot::new(events, records, sources, vec![]).unwrap();
    let today = snapshot.overview(tomorrow - 1, 5);
    assert!(today.corrections.is_empty());
    assert_eq!(today.changes.len(), 2);
    assert!(today.changes.iter().any(|card| card.id == 2));
    let disputed = &today
        .changes
        .iter()
        .find(|card| card.id == 1)
        .unwrap()
        .update;
    assert_eq!(disputed.estimate, EstimateView::Disputed);
    assert_eq!(disputed.evidence.len(), 103);
    assert_eq!(disputed.evidence[0].role, EvidenceRole::Context);
    assert_eq!(disputed.evidence[1].role, EvidenceRole::Contradicts);
    assert_eq!(disputed.evidence[1].citation.passage, 2);
    assert!(
        disputed.evidence[2..]
            .iter()
            .all(|e| e.role == EvidenceRole::Copy)
    );
    let next = snapshot.overview(tomorrow, 5);
    assert_eq!(next.corrections.len(), 1);
    assert_eq!(next.corrections[0].id, 1);
    assert_eq!(
        next.corrections[0].update.estimate,
        EstimateView::Reported(900)
    );
}
