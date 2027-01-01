use super::super::{BriefingDay, BriefingMode, BriefingState, GraphSelection};

#[test]
fn selecting_the_current_tab_preserves_forward_until_a_new_branch() {
    let mut state = BriefingState::default();
    state.navigate_mode(BriefingMode::Following);
    state.navigate_mode(BriefingMode::Overview);
    state.navigate_back();
    assert_eq!(state.mode, BriefingMode::Following);
    state.navigate_mode(BriefingMode::Following);
    assert!(state.can_navigate_forward());
    state.navigate_mode(BriefingMode::Overview);
    assert!(!state.can_navigate_forward());
    state.navigate_back();
    assert_eq!(state.mode, BriefingMode::Following);
}

#[test]
fn following_list_is_refreshed_after_reader_changes_in_overview() {
    let mut state = BriefingState::default();
    state.navigate_mode(BriefingMode::Following);
    assert!(state.following_page().cards.is_empty());
    state.navigate_mode(BriefingMode::Overview);
    state.follow(1);
    state.navigate_back();
    assert_eq!(state.mode, BriefingMode::Following);
    let card = &state.following_page().cards[0];
    assert_eq!(state.selected_update, Some(card.update.key));
    assert!(state.can_navigate_forward());
    state.navigate_forward();
    assert_eq!(state.mode, BriefingMode::Overview);
}

#[test]
fn mode_history_restores_detail_evidence_and_list_position() {
    let mut state = BriefingState {
        list_scroll: 42.0,
        ..BriefingState::default()
    };
    state.navigate_event(4);
    state.enter_navigation_detail("card-four".into());
    let update = state.selected_update.unwrap();
    let citation = state.selected_detail().unwrap().card.update.evidence[0]
        .citation
        .clone();
    state.event_scroll = 120.0;
    state.show_evidence_from(citation.clone(), Some("source".into()));
    state.evidence_scroll = 35.0;

    state.navigate_mode(BriefingMode::Following);
    assert_eq!(state.mode, BriefingMode::Following);
    assert!(!state.is_navigation_detail());
    assert!(state.selected_evidence().is_none());
    state.list_scroll = 18.0;
    state.navigate_back();
    assert_eq!(state.mode, BriefingMode::Overview);
    assert_eq!(state.selected_update, Some(update));
    assert_eq!(state.selected_evidence().unwrap().citation, citation);
    assert_eq!(state.return_focus.as_deref(), Some("card-four"));
    assert_eq!(state.list_scroll, 42.0);
    assert_eq!(state.event_scroll, 120.0);
    assert_eq!(state.evidence_scroll, 35.0);
    state.navigate_forward();
    assert_eq!(state.mode, BriefingMode::Following);
    assert_eq!(state.list_scroll, 18.0);
    state.navigate_mode(BriefingMode::Following);
    state.navigate_back();
    assert!(state.can_navigate_forward());
    state.navigate_mode(BriefingMode::Overview);
    assert!(!state.can_navigate_forward());
}

#[test]
fn mode_switch_preserves_pages_and_filter_changes_prune_history() {
    use siftivra_core::briefing::BriefingFilter;
    let mut json: serde_json::Value =
        serde_json::from_slice(include_bytes!("../example.json")).unwrap();
    let template = json["events"][0].clone();
    json["events"] = (1..=53)
        .map(|id| {
            let mut event = template.clone();
            event["id"] = id.into();
            event["title"] = format!("Synthetic event {id}").into();
            event
        })
        .collect::<Vec<_>>()
        .into();
    let loaded = super::super::input::decode(&serde_json::to_vec(&json).unwrap()).unwrap();
    let mut state = BriefingState::new(loaded);
    for id in 1..=53 {
        state.follow(id);
    }
    state.reviewed_next();
    state.reviewed_next();
    let selected = state.selected_update;
    state.list_scroll = 91.0;
    state.navigate_mode(BriefingMode::Following);
    state.reviewed_next();
    assert_eq!(state.following_page().page, 1);
    state.navigate_mode(BriefingMode::Following);
    assert_eq!(state.following_page().page, 1);
    state.navigate_back();
    assert_eq!(state.mode, BriefingMode::Following);
    assert_eq!(state.following_page().page, 0);
    state.navigate_back();
    assert_eq!(state.reviewed_page().page, 2);
    assert_eq!(state.selected_update, selected);
    assert_eq!(state.list_scroll, 91.0);
    state.navigate_forward();
    state.set_filter(BriefingFilter {
        region: Some("missing".into()),
        ..Default::default()
    });
    assert!(!state.can_navigate_back());
    assert!(!state.can_navigate_forward());
    assert!(state.following_page().cards.is_empty());
    state.navigate_mode(BriefingMode::Overview);
    assert!(state.reviewed_page().overview.corrections.is_empty());
}

#[test]
fn escape_does_not_unwind_into_another_mode() {
    let mut state = BriefingState::default();
    state.navigate_mode(BriefingMode::Following);
    state.navigate_mode(BriefingMode::Overview);
    state.navigate_event(4);
    state.enter_navigation_detail("card-four".into());
    state.navigate_to_list();
    assert_eq!(state.mode, BriefingMode::Overview);
    assert!(!state.is_navigation_detail());
    assert!(state.can_navigate_forward());
}

#[test]
fn history_restores_event_evidence_graph_and_opener() {
    let mut state = BriefingState {
        list_scroll: 42.0,
        ..BriefingState::default()
    };
    state.navigate_event(4);
    state.enter_navigation_detail("card-four".into());
    let update = state.selected_update.unwrap();
    let citation = state.selected_detail().unwrap().card.update.evidence[0]
        .citation
        .clone();
    state
        .graph
        .select(update, GraphSelection::Source(citation.clone()));
    state.event_scroll = 120.0;
    state.show_evidence_from(citation.clone(), Some("graph-record".into()));
    state.evidence_scroll = 35.0;
    assert!(state.can_navigate_back());
    assert!(!state.can_navigate_forward());

    state.navigate_back();
    assert!(state.selected_evidence().is_none());
    assert_eq!(state.selected_update, Some(update));
    assert_eq!(
        state.graph.selection(update),
        Some(GraphSelection::Source(citation.clone()))
    );
    assert_eq!(
        state.take_navigation_restore().unwrap().0.as_deref(),
        Some("graph-record")
    );
    assert!(state.can_navigate_forward());

    state.navigate_back();
    assert!(!state.is_navigation_detail());
    let (focus, offset, _) = state.take_navigation_restore().unwrap();
    assert_eq!(focus.as_deref(), Some("card-four"));
    assert_eq!(offset, 42.0);
    assert!(!state.can_navigate_back());
    state.navigate_forward();
    assert!(state.is_navigation_detail());
    state.navigate_forward();
    assert_eq!(state.selected_evidence().unwrap().citation, citation);
    assert_eq!(state.evidence_scroll, 35.0);
}

#[test]
fn new_destinations_and_scope_changes_discard_forward_history() {
    let mut state = BriefingState::default();
    state.navigate_event(4);
    state.navigate_event(2);
    state.navigate_back();
    assert!(state.can_navigate_forward());
    state.navigate_event(1);
    assert!(!state.can_navigate_forward());
    state.navigate_back();
    assert!(state.can_navigate_forward());
    state.set_day(BriefingDay::Yesterday);
    assert!(!state.can_navigate_back());
    assert!(!state.can_navigate_forward());
}

#[test]
fn invalid_destinations_do_not_change_history() {
    let mut state = BriefingState::default();
    state.navigate_event(4);
    state.navigate_back();
    state.navigate_event(u64::MAX);
    assert!(!state.can_navigate_back());
    assert!(state.can_navigate_forward());
    state.navigate_forward();
    assert_eq!(state.selected_event, Some(4));
}

#[test]
fn escape_to_list_keeps_forward_path_and_history_is_bounded() {
    let mut state = BriefingState::default();
    state.navigate_event(4);
    state.enter_navigation_detail("card-four".into());
    state.navigate_event(2);
    state.navigate_to_list();
    assert!(!state.is_navigation_detail());
    assert!(state.can_navigate_forward());
    state.navigate_forward();
    assert_eq!(state.selected_event, Some(4));

    for i in 0..100 {
        state.navigate_event(if i % 2 == 0 { 1 } else { 2 });
    }
    let mut count = 0;
    while state.can_navigate_back() {
        state.navigate_back();
        count += 1;
    }
    assert_eq!(count, 64);
}

#[test]
fn following_reader_changes_keep_a_route_to_the_list() {
    use crate::state::State;

    for pause in [false, true] {
        let mut state = State::default();
        state.briefing_follow(1);
        state.briefing_show_following();
        state.briefing.compact_layout = true;
        let card = state.briefing.following_page().cards.remove(0);
        let opener = super::super::card_focus_key("following", &card);
        state.briefing_select_update(card.update.key);
        state.briefing_enter_detail(opener);
        let citation = state
            .briefing
            .selected_detail()
            .unwrap()
            .card
            .update
            .evidence[0]
            .citation
            .clone();
        state.briefing_show_evidence(citation);
        state.briefing_go_back();
        state.briefing.take_navigation_restore();
        state.briefing.take_evidence_return();
        assert!(state.briefing_can_go_forward());

        if pause {
            state.briefing_pause(card.id);
        } else {
            state.briefing_acknowledge(card.update.key);
        }
        assert!(state.briefing.compact_detail);
        assert!(state.briefing_can_go_back());
        assert!(!state.briefing_can_go_forward());
        state.briefing_go_back();
        assert!(!state.briefing.compact_detail);
        assert!(!state.briefing.is_navigation_detail());
        let (focus, _, _) = state.briefing.take_navigation_restore().unwrap();
        let page = state.briefing.following_page();
        let expected = page
            .cards
            .iter()
            .find(|c| c.id == card.id)
            .or_else(|| page.cards.first())
            .map(|c| super::super::card_focus_key("following", c))
            .unwrap_or_else(|| "briefing-following".into());
        assert_eq!(focus.as_deref(), Some(expected.as_str()));
    }
}
