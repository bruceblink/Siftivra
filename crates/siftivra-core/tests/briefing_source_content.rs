use siftivra_core::briefing::*;
use siftivra_core::evidence::Citation;
use siftivra_core::vnext::CanonicalArticleUrl;

fn source(kind: SourceContentKind, excerpt: &str) -> SourceText {
    SourceText {
        citation: Citation {
            url: CanonicalArticleUrl::parse("https://example.test/report").unwrap(),
            version: 2,
            passage: 3,
        },
        source: "Synthetic report".into(),
        excerpt: excerpt.into(),
        content_kind: kind,
        visible_ms: 10,
    }
}

fn snapshot(source: SourceText) -> Result<Snapshot, Error> {
    let event = Event {
        id: 1,
        title: "Synthetic event".into(),
        region: "Region".into(),
        topic: "Topic".into(),
        importance: 1,
        lane: Lane::Change,
        updates: vec![Update {
            node: 1,
            version: 1,
            occurred_ms: 10,
            visible_ms: 10,
            kind: UpdateKind::Announced,
            text: "A statement was issued.".into(),
            limitation: "Outcome unknown.".into(),
            links: vec![Link {
                citation: source.citation.clone(),
                role: EvidenceRole::Context,
            }],
            claim: None,
        }],
        series: vec![],
    };
    Snapshot::new(vec![event], vec![], vec![source], vec![])
}

#[test]
fn content_kind_and_citation_survive_evidence_projection() {
    for (kind, excerpt) in [
        (SourceContentKind::AuthorizedExcerpt, "A recorded passage."),
        (SourceContentKind::Summary, "A summary of the report."),
        (SourceContentKind::Restricted, ""),
    ] {
        let source = source(kind, excerpt);
        let citation = source.citation.clone();
        let snapshot = snapshot(source).unwrap();
        assert!(snapshot.source(&citation, 9).is_none());
        assert_eq!(snapshot.source(&citation, 10).unwrap().content_kind, kind);
        let detail = snapshot.detail(1, &Reader::default(), 10).unwrap();
        let item = &detail.card.update.evidence[0];
        assert_eq!(item.content_kind, kind);
        assert_eq!(item.excerpt, excerpt);
        assert_eq!(item.citation, citation);
        assert_eq!(item.role, EvidenceRole::Context);
    }
}

#[test]
fn restricted_content_cannot_silently_store_text() {
    assert!(snapshot(source(SourceContentKind::Restricted, "Private text")).is_err());
    assert!(snapshot(source(SourceContentKind::Restricted, " ")).is_err());
    assert!(snapshot(source(SourceContentKind::AuthorizedExcerpt, "")).is_err());
    assert!(snapshot(source(SourceContentKind::Summary, " ")).is_err());
}
