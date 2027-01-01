use super::{Key, KeyEvent, Mods, Runtime, State, click, has, key, runtime};
use crate::briefing::{BriefingDay, BriefingState, GraphSelection, LoadedBriefing};
use crate::design_system::Appearance;
use siftivra_core::briefing::{
    Event, EvidenceRole, Lane, Link, Snapshot, SourceText, Update, UpdateKey, UpdateKind,
};
use siftivra_core::evidence::Citation;
use siftivra_core::vnext::CanonicalArticleUrl;

fn settle(runtime: &mut Runtime<State>) {
    for _ in 0..8 {
        runtime.frame(1.0 / 60.0);
    }
}

fn selected_key(runtime: &Runtime<State>) -> UpdateKey {
    runtime.state.briefing.selected_update.unwrap()
}

fn graph_key(prefix: &str, key: UpdateKey, index: usize) -> String {
    format!(
        "graph-{prefix}-{}-{}-{}-{index}",
        key.event, key.node, key.version
    )
}

fn focused(runtime: &Runtime<State>, key: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|e| e.key.as_deref() == Some(key) && e.focused && !e.exiting)
}

fn tab_to(runtime: &mut Runtime<State>, target: &str) {
    for _ in 0..160 {
        key(runtime, Key::Tab);
        if focused(runtime, target) {
            return;
        }
    }
    panic!("Tab did not reach {target}");
}

#[test]
fn graph_nodes_and_lines_open_their_own_record_and_restore_focus() {
    for width in [720.0, 1100.0] {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let mut rt = runtime(width, appearance);
            rt.state.briefing.select_event(1);
            rt.state.briefing.compact_detail = rt.state.briefing.compact_layout;
            rt.invalidate();
            settle(&mut rt);
            let key_id = selected_key(&rt);
            let detail = rt.state.briefing.selected_detail().unwrap();
            let evidence = &detail.card.update.evidence;
            let index = evidence
                .iter()
                .position(|e| e.role == EvidenceRole::Contradicts)
                .unwrap();
            let item = &evidence[index];
            let edge = graph_key("edge", key_id, index);
            let node = graph_key("source", key_id, index);
            let record = graph_key("record", key_id, index);
            assert!(has(&rt, "briefing-timeline"));
            assert!(!has(&rt, "briefing-relationship-graph"));
            click(&mut rt, "briefing-view-graph");
            settle(&mut rt);
            assert!(has(&rt, "briefing-relationship-graph"));
            assert!(!has(&rt, "briefing-timeline"));

            let element = |name: &str| {
                rt.elements()
                    .into_iter()
                    .find(|e| e.key.as_deref() == Some(name))
                    .unwrap()
            };
            let line = element(&edge);
            let source = element(&node);
            assert!(line.rect[0] + line.rect[2] <= source.rect[0] + 0.1);
            assert!((line.rect[1] - source.rect[1]).abs() < 0.1);
            assert!(line.label.as_deref().unwrap().contains("Contradicts"));

            click(&mut rt, &edge);
            settle(&mut rt);
            assert_eq!(
                rt.state.briefing.graph.selection(key_id),
                Some(GraphSelection::Relationship(item.citation.clone()))
            );
            assert!(has(&rt, &record));
            let label_key = graph_key("source-label", key_id, index);
            let label = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(&label_key))
                .unwrap();
            assert_eq!(
                label.text.as_deref(),
                Some(format!("Contradicts · {}", item.source).as_str())
            );
            let heading = graph_key("source-heading", key_id, index);
            let heading = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(&heading))
                .unwrap()
                .rect;
            let viewport = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some("briefing-detail-scroll"))
                .unwrap()
                .rect;
            assert!(
                heading[1] >= viewport[1] - 1.0
                    && heading[1] + heading[3] <= viewport[1] + viewport[3] + 1.0
            );
            rt.update(|_, tx| tx.scroll_into_view_in("briefing-detail-scroll", &record));
            settle(&mut rt);
            let offset = rt.scroll_offset_f64("briefing-detail-scroll").unwrap().1;
            click(&mut rt, &record);
            settle(&mut rt);
            assert_eq!(
                rt.state.briefing.selected_evidence().unwrap().citation,
                item.citation
            );
            assert!(focused(&rt, "briefing-evidence-title"));
            rt.key(KeyEvent {
                key: Key::Escape,
                mods: Mods::default(),
            });
            settle(&mut rt);
            assert!(focused(&rt, &record));
            assert!(
                (rt.scroll_offset_f64("briefing-detail-scroll").unwrap().1 - offset).abs() < 2.0
            );

            tab_to(&mut rt, &node);
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            assert_eq!(
                rt.state.briefing.graph.selection(key_id),
                Some(GraphSelection::Source(item.citation.clone()))
            );
            assert!(has(&rt, &record));
            let label = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(&label_key))
                .unwrap();
            assert_eq!(label.text.as_deref(), Some(item.source.as_str()));
            tab_to(&mut rt, &edge);
            key(&mut rt, Key::Enter);
            settle(&mut rt);
            assert_eq!(
                rt.state.briefing.graph.selection(key_id),
                Some(GraphSelection::Relationship(item.citation.clone()))
            );
            click(&mut rt, "briefing-view-timeline");
            settle(&mut rt);
            assert!(has(&rt, "briefing-timeline"));
            assert_eq!(rt.state.briefing.selected_update, Some(key_id));
        }
    }
}

#[test]
fn graph_selection_does_not_survive_another_event_or_cutoff() {
    let mut rt = runtime(1100.0, Appearance::Dark);
    rt.state.briefing.select_event(1);
    let detail = rt.state.briefing.selected_detail().unwrap();
    let key_id = detail.card.update.key;
    let citation = detail.card.update.evidence[0].citation.clone();
    rt.state
        .briefing
        .graph
        .select(key_id, GraphSelection::Relationship(citation));
    rt.state.briefing.select_event(2);
    let other = rt.state.briefing.selected_update.unwrap();
    assert!(!rt.state.briefing.graph.visible(other));
    rt.state.briefing.select_event(1);
    assert!(!rt.state.briefing.graph.visible(key_id));
    rt.state.briefing.graph.show(key_id, true);
    rt.state.briefing.set_day(BriefingDay::Yesterday);
    rt.state.briefing.select_event(1);
    let old = rt.state.briefing.selected_update.unwrap();
    assert_ne!(old, key_id);
    assert_eq!(rt.state.briefing.graph.selection(old), None);
    assert!(!rt.state.briefing.graph.visible(old));
    rt.state.briefing.set_day(BriefingDay::Today);
    rt.state.briefing.select_event(1);
    assert_eq!(rt.state.briefing.graph.selection(key_id), None);
}

fn many_sources() -> LoadedBriefing {
    let sources: Vec<_> = (0..8)
        .map(|i| SourceText {
            citation: Citation {
                url: CanonicalArticleUrl::parse(&format!("https://graph.example/source/{i}"))
                    .unwrap(),
                version: 1,
                passage: 1,
            },
            source: format!("Synthetic source {i}"),
            excerpt: format!("Recorded passage {i}"),
            content_kind: siftivra_core::briefing::SourceContentKind::AuthorizedExcerpt,
            visible_ms: 10,
        })
        .collect();
    let links = sources
        .iter()
        .enumerate()
        .map(|(i, source)| Link {
            citation: source.citation.clone(),
            role: if i == 7 {
                EvidenceRole::Contradicts
            } else {
                EvidenceRole::Supports
            },
        })
        .collect();
    let event = Event {
        id: 9,
        title: "Synthetic graph event".into(),
        region: "Test region".into(),
        topic: "Test topic".into(),
        importance: 1,
        lane: Lane::Change,
        updates: vec![Update {
            node: 1,
            version: 1,
            occurred_ms: 10,
            visible_ms: 10,
            kind: UpdateKind::Context,
            text: "Synthetic update".into(),
            limitation: "Synthetic limitation".into(),
            links,
            claim: None,
        }],
        series: vec![],
    };
    LoadedBriefing {
        dataset: "graph-test".into(),
        snapshot: Snapshot::new(vec![event], vec![], sources, vec![]).unwrap(),
        example: true,
        as_of_ms: 10,
    }
}

#[test]
fn graph_pages_every_direct_source_including_counterevidence() {
    let mut rt = runtime(1100.0, Appearance::Light);
    rt.state.briefing = BriefingState::new(many_sources());
    rt.invalidate();
    settle(&mut rt);
    let key_id = selected_key(&rt);
    click(&mut rt, "briefing-view-graph");
    settle(&mut rt);
    assert!(has(&rt, &graph_key("source", key_id, 5)));
    assert!(!has(&rt, &graph_key("source", key_id, 6)));
    click(&mut rt, "graph-next");
    settle(&mut rt);
    assert!(!has(&rt, &graph_key("source", key_id, 5)));
    let edge = graph_key("edge", key_id, 7);
    click(&mut rt, &edge);
    settle(&mut rt);
    let detail = rt.state.briefing.selected_detail().unwrap();
    let last = detail.card.update.evidence.last().unwrap();
    assert_eq!(last.role, EvidenceRole::Contradicts);
    assert_eq!(
        rt.state.briefing.graph.selection(key_id),
        Some(GraphSelection::Relationship(last.citation.clone()))
    );
    click(&mut rt, "graph-previous");
    settle(&mut rt);
    assert_eq!(rt.state.briefing.graph.selection(key_id), None);
    assert!(has(&rt, &graph_key("source", key_id, 0)));
}
