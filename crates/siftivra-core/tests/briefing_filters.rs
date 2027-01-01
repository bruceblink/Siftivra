use siftivra_core::briefing::*;
use siftivra_core::evidence::Citation;
use siftivra_core::vnext::CanonicalArticleUrl;

fn event(id: u64, region: &str, topic: &str, time: u64) -> (Event, SourceText) {
    let citation = Citation {
        url: CanonicalArticleUrl::parse(&format!("https://example.test/{id}")).unwrap(),
        version: 1,
        passage: 1,
    };
    let source = SourceText {
        citation: citation.clone(),
        source: "Synthetic".into(),
        excerpt: "Reviewed source".into(),
        content_kind: SourceContentKind::AuthorizedExcerpt,
        visible_ms: time,
    };
    let event = Event {
        id,
        title: format!("Event {id}"),
        region: region.into(),
        topic: topic.into(),
        importance: 1,
        lane: Lane::Change,
        series: vec![],
        updates: vec![Update {
            node: 1,
            version: 1,
            occurred_ms: time,
            visible_ms: time,
            kind: UpdateKind::Announced,
            text: "Reviewed statement".into(),
            limitation: "Unknown".into(),
            claim: None,
            links: vec![Link {
                citation,
                role: EvidenceRole::Context,
            }],
        }],
    };
    (event, source)
}

#[test]
fn filters_use_visible_events_and_following_options_use_only_followed_events() {
    let (a, sa) = event(1, "North", "Health", 10);
    let (b, sb) = event(2, "South", "Energy", 20);
    let (c, sc) = event(3, "Future", "Future topic", 30);
    let snapshot = Snapshot::new(vec![a, b, c], vec![], vec![sa, sb, sc], vec![]).unwrap();
    let mut reader = Reader::default();
    reader.follow(2);
    reader.follow(3);
    assert_eq!(snapshot.overview_options(20).regions, ["North", "South"]);
    assert_eq!(snapshot.following_options(&reader, 20).regions, ["South"]);
    let filter = BriefingFilter {
        since_ms: Some(15),
        region: Some("South".into()),
        topic: Some("Energy".into()),
    };
    assert_eq!(snapshot.overview_filtered(20, 5, &filter).changes[0].id, 2);
    assert_eq!(
        snapshot.following_filtered(&reader, 20, 5, &filter)[0].id,
        2
    );
    assert!(
        snapshot
            .overview_filtered(19, 5, &filter)
            .changes
            .is_empty()
    );
    reader.set_personalization(false);
    assert_eq!(
        snapshot.following_options(&reader, 20),
        FilterOptions::default()
    );
    assert!(
        snapshot
            .following_filtered(&reader, 20, 5, &filter)
            .is_empty()
    );
    assert_eq!(snapshot.overview_filtered(20, 5, &filter).changes[0].id, 2);
}
