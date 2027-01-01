//! Pagination must reach every reviewed item without changing public ranking.
use std::collections::BTreeSet;

use siftivra_core::briefing::*;
use siftivra_core::evidence::Citation;
use siftivra_core::vnext::CanonicalArticleUrl;

fn fixture() -> Snapshot {
    let citation = Citation {
        url: CanonicalArticleUrl::parse("https://example.test/source").unwrap(),
        version: 1,
        passage: 1,
    };
    let source = SourceText {
        citation: citation.clone(),
        source: "Synthetic source".into(),
        excerpt: "Synthetic reviewed excerpt".into(),
        content_kind: SourceContentKind::AuthorizedExcerpt,
        visible_ms: 1,
    };
    let events = (1..=107)
        .map(|id| {
            let (lane, kind) = match id {
                1..=53 => (Lane::Change, UpdateKind::Correction),
                54..=76 => (Lane::Trend, UpdateKind::Context),
                _ => (Lane::Change, UpdateKind::Planned),
            };
            Event {
                id,
                title: format!("Event {id}"),
                region: if id <= 53 { "North" } else { "South" }.into(),
                topic: "Test".into(),
                importance: 1,
                lane,
                updates: vec![Update {
                    node: 1,
                    version: 1,
                    occurred_ms: id,
                    visible_ms: id,
                    kind,
                    text: format!("Update {id}"),
                    limitation: "Execution unknown".into(),
                    links: vec![Link {
                        citation: citation.clone(),
                        role: EvidenceRole::Context,
                    }],
                    claim: None,
                }],
                series: vec![],
            }
        })
        .collect();
    Snapshot::new(events, vec![], vec![source], vec![]).unwrap()
}

#[test]
fn all_lanes_are_reachable_with_stable_independent_pages() {
    let snapshot = fixture();
    let filter = BriefingFilter::default();
    let first = snapshot.overview_page(200, &filter, 0, 20);
    assert_eq!(first.pages, 3);
    assert_eq!(first.overview.corrections.len(), 20);
    assert_eq!(first.overview.trends.len(), 20);
    assert_eq!(first.overview.changes.len(), 20);
    let mut corrections = BTreeSet::new();
    let mut trends = BTreeSet::new();
    let mut changes = BTreeSet::new();
    for page in 0..first.pages {
        let view = snapshot.overview_page(200, &filter, page, 20);
        corrections.extend(view.overview.corrections.iter().map(|c| c.id));
        trends.extend(view.overview.trends.iter().map(|c| c.id));
        changes.extend(view.overview.changes.iter().map(|c| c.id));
    }
    assert_eq!(
        (corrections.len(), trends.len(), changes.len()),
        (53, 23, 31)
    );
    assert_eq!(snapshot.overview_page(200, &filter, usize::MAX, 20).page, 2);
    let north = BriefingFilter {
        region: Some("North".into()),
        ..Default::default()
    };
    let filtered = snapshot.overview_page(200, &north, 9, 20);
    assert_eq!((filtered.page, filtered.pages), (2, 3));
    assert!(filtered.overview.changes.is_empty());
    assert_eq!(snapshot.overview_page(10, &filter, 9, 20).page, 0);
}

#[test]
fn following_pages_are_complete_and_public_order_is_independent() {
    let snapshot = fixture();
    let filter = BriefingFilter::default();
    let original = snapshot.overview_page(200, &filter, 0, 20);
    let mut reader = Reader::default();
    for id in 1..=107 {
        assert!(reader.follow(id));
    }
    let mut ids = BTreeSet::new();
    let first = snapshot.following_page(&reader, 200, &filter, 0, 20);
    assert_eq!(first.pages, 6);
    for page in 0..first.pages {
        ids.extend(
            snapshot
                .following_page(&reader, 200, &filter, page, 20)
                .cards
                .iter()
                .map(|c| c.id),
        );
    }
    assert_eq!(ids.len(), 107);
    assert_eq!(
        snapshot
            .following_page(&reader, 200, &filter, usize::MAX, 20)
            .page,
        5
    );
    reader.set_personalization(false);
    assert!(
        snapshot
            .following_page(&reader, 200, &filter, 2, 20)
            .cards
            .is_empty()
    );
    assert_eq!(snapshot.overview_page(200, &filter, 0, 20), original);
}

#[test]
fn a_late_correction_is_reviewed_before_the_newer_event_progress() {
    let citation = Citation {
        url: CanonicalArticleUrl::parse("https://example.test/source").unwrap(),
        version: 1,
        passage: 1,
    };
    let source = SourceText {
        citation: citation.clone(),
        source: "Source".into(),
        excerpt: "Excerpt".into(),
        content_kind: SourceContentKind::AuthorizedExcerpt,
        visible_ms: 1,
    };
    let update = |node, version, occurred_ms, visible_ms, kind| Update {
        node,
        version,
        occurred_ms,
        visible_ms,
        kind,
        text: "Statement".into(),
        limitation: "Unknown".into(),
        links: vec![Link {
            citation: citation.clone(),
            role: EvidenceRole::Context,
        }],
        claim: None,
    };
    let event = Event {
        id: 1,
        title: "Event".into(),
        region: "North".into(),
        topic: "Test".into(),
        importance: 1,
        lane: Lane::Change,
        updates: vec![
            update(1, 1, 10, 10, UpdateKind::Planned),
            update(2, 1, 30, 30, UpdateKind::Effective),
            update(1, 2, 10, 50, UpdateKind::Correction),
        ],
        series: vec![],
    };
    let snapshot = Snapshot::new(vec![event], vec![], vec![source], vec![]).unwrap();
    let mut reader = Reader::default();
    reader.follow(1);
    for (node, version) in [(1, 1), (2, 1)] {
        assert!(snapshot.mark_seen(
            &mut reader,
            UpdateKey {
                event: 1,
                node,
                version
            },
            40
        ));
    }
    let filter = BriefingFilter::default();
    let before = snapshot.following_page(&reader, 40, &filter, 0, 20);
    assert_eq!(before.cards[0].update.key.node, 2);
    let after = snapshot.following_page(&reader, 50, &filter, 0, 20);
    let correction = after.cards[0].update.key;
    assert_eq!((correction.node, correction.version), (1, 2));
    assert_eq!(after.cards[0].reason, SelectionReason::Correction);
    assert!(snapshot.mark_seen(&mut reader, correction, 50));
    let reviewed = snapshot.following_page(&reader, 50, &filter, 0, 20);
    assert_eq!(reviewed.cards[0].update.key.node, 2);
    let timeline = snapshot.detail(1, &reader, 50).unwrap().timeline;
    assert_eq!(
        timeline.iter().map(|u| u.occurred_ms).collect::<Vec<_>>(),
        vec![10, 10, 30]
    );
}

#[test]
fn zero_limit_returns_no_cards() {
    let snapshot = fixture();
    let filter = BriefingFilter::default();
    let page = snapshot.overview_page(200, &filter, 9, 0);
    assert_eq!((page.page, page.pages), (0, 1));
    assert!(
        page.overview.changes.is_empty()
            && page.overview.trends.is_empty()
            && page.overview.corrections.is_empty()
    );
    let mut reader = Reader::default();
    reader.follow(1);
    let page = snapshot.following_page(&reader, 200, &filter, 9, 0);
    assert_eq!((page.page, page.pages), (0, 1));
    assert!(page.cards.is_empty());
}
