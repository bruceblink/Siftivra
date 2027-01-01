//! Explicit topic rules never change the public overview or mark updates seen.
use siftivra_core::briefing::*;
use siftivra_core::evidence::Citation;
use siftivra_core::vnext::CanonicalArticleUrl;

fn snapshot() -> Snapshot {
    let citation = Citation {
        url: CanonicalArticleUrl::parse("https://example.test/source").unwrap(),
        version: 1,
        passage: 1,
    };
    let source = SourceText {
        citation: citation.clone(),
        source: "Synthetic".into(),
        excerpt: "Reviewed example".into(),
        content_kind: SourceContentKind::AuthorizedExcerpt,
        visible_ms: 10,
    };
    let events = [
        (1, "Rust release"),
        (2, "Rust tutorial"),
        (3, "Compiler update"),
    ]
    .into_iter()
    .map(|(id, title)| Event {
        id,
        title: title.into(),
        region: "Local".into(),
        topic: "Technology".into(),
        importance: 5,
        lane: Lane::Change,
        updates: vec![Update {
            node: 1,
            version: 1,
            occurred_ms: 10,
            visible_ms: 10,
            kind: UpdateKind::Announced,
            text: "Reviewed update".into(),
            limitation: "Unknown impact".into(),
            links: vec![Link {
                citation: citation.clone(),
                role: EvidenceRole::Context,
            }],
            claim: None,
        }],
        series: vec![],
    })
    .collect();
    Snapshot::new(events, vec![], vec![source], vec![]).unwrap()
}

fn rule() -> TopicRule {
    TopicRule {
        id: 1,
        name: "Rust changes".into(),
        topic: "Rust".into(),
        aliases: vec!["Compiler".into()],
        exclusions: vec!["tutorial".into()],
        paused: false,
    }
}

#[test]
fn preview_confirm_pause_and_restore_are_independent_of_public_and_seen() {
    let snapshot = snapshot();
    let mut reader = Reader::default();
    let public = snapshot.overview(10, 50);
    let preview = snapshot.preview_rule(&rule(), 10).unwrap();
    assert_eq!(preview.total, 2);
    assert!(snapshot.following(&reader, 10, 50).is_empty());
    assert!(reader.save_rule(preview.rule));
    assert_eq!(snapshot.following(&reader, 10, 50).len(), 2);
    assert_eq!(snapshot.overview(10, 50), public);
    assert!(reader.state().seen.is_empty());
    assert!(reader.follow(2)); // Explicit follows bypass rule exclusions.
    assert_eq!(snapshot.following(&reader, 10, 50).len(), 3);
    assert!(snapshot.unfollow_event(1, &mut reader));
    assert!(reader.pause_rule(1, true));
    assert!(reader.pause_rule(1, false));
    assert_eq!(snapshot.event_follow_state(1, &reader), None);
    let mut restored = Reader::from_state(reader.state()).unwrap();
    assert_eq!(snapshot.event_follow_state(1, &restored), None);
    assert!(restored.reset_rules());
    assert_eq!(
        snapshot.event_follow_state(2, &restored),
        Some(FollowState::Active)
    );
    assert!(restored.save_rule(rule()));
    assert_eq!(
        snapshot.event_follow_state(1, &restored),
        Some(FollowState::Active)
    );
}

#[test]
fn invalid_rules_do_not_change_state() {
    let mut reader = Reader::default();
    let mut invalid = rule();
    invalid.exclusions = vec!["x".repeat(129)];
    assert!(snapshot().preview_rule(&invalid, 10).is_none());
    assert!(!reader.save_rule(invalid));
    assert!(reader.rules().is_empty());
}

#[test]
fn unfollow_while_matching_rule_is_paused_survives_resume() {
    let snapshot = snapshot();
    let mut reader = Reader::default();
    assert!(reader.save_rule(rule()));
    assert!(reader.follow(1));
    assert!(reader.pause_rule(1, true));
    assert!(snapshot.unfollow_event(1, &mut reader));
    assert!(reader.pause_rule(1, false));
    assert_eq!(snapshot.event_follow_state(1, &reader), None);
    assert!(
        !snapshot
            .following(&reader, 10, 50)
            .iter()
            .any(|card| card.id == 1)
    );
}
