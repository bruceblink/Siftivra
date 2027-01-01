//! Bounded session history for the current briefing. Scope changes discard it.

use super::{
    BriefingMode, BriefingState, Citation, EvidenceReturn, GraphState, UpdateKey, card_focus_key,
};

const HISTORY_LIMIT: usize = 64;

#[derive(Clone)]
struct Destination {
    mode: BriefingMode,
    page: usize,
    report_offset: usize,
    detail: bool,
    event: Option<u64>,
    update: Option<UpdateKey>,
    graph: GraphState,
    evidence: Option<Citation>,
    evidence_return: Option<EvidenceReturn>,
    opener: Option<String>,
    list_scroll: f64,
    event_scroll: f64,
    evidence_scroll: f64,
    viewport: [f32; 2],
    reveal: bool,
}

impl Destination {
    fn same_place(&self, other: &Self) -> bool {
        self.mode == other.mode
            && self.page == other.page
            && self.report_offset == other.report_offset
            && self.detail == other.detail
            && self.event == other.event
            && self.update == other.update
            && self.evidence == other.evidence
    }
}

#[derive(Default)]
pub(super) struct History {
    back: Vec<Destination>,
    forward: Vec<Destination>,
    detail: bool,
    restore: Option<(Option<String>, f64, [f32; 2], bool)>,
}

impl BriefingState {
    pub(crate) fn reset_navigation(&mut self) {
        self.navigation = History::default();
    }

    /// Reader changes can reorder the Following list while detail stays open.
    pub(crate) fn invalidate_navigation(&mut self) {
        let detail = self.navigation.detail;
        self.navigation = History {
            detail,
            ..History::default()
        };
        if !detail {
            return;
        }
        let page = self.following_page();
        let card = page
            .cards
            .iter()
            .find(|card| Some(card.id) == self.selected_event)
            .or_else(|| page.cards.first());
        let opener = card
            .map(|card| card_focus_key("following", card))
            .unwrap_or_else(|| "briefing-following".into());
        let mut list = self.destination();
        list.detail = false;
        list.event = card.map(|card| card.id);
        list.update = card.map(|card| card.update.key);
        list.graph = GraphState::default();
        list.evidence = None;
        list.evidence_return = None;
        list.opener = Some(opener.clone());
        list.reveal = card.is_some();
        self.return_focus = Some(opener);
        self.navigation.back.push(list);
    }

    fn destination(&self) -> Destination {
        Destination {
            mode: self.mode,
            page: self.reviewed_page_index,
            report_offset: self.report_offset,
            detail: self.navigation.detail,
            event: self.selected_event,
            update: self.selected_update,
            graph: self.graph.clone(),
            evidence: self.evidence.clone(),
            evidence_return: self.evidence_return.clone(),
            opener: self.return_focus.clone(),
            list_scroll: self.list_scroll,
            event_scroll: self.event_scroll,
            evidence_scroll: self.evidence_scroll,
            viewport: self.detail_viewport,
            reveal: false,
        }
    }

    fn record_destination(&mut self, previous: Destination) {
        if previous.same_place(&self.destination()) {
            return;
        }
        if self.navigation.back.len() == HISTORY_LIMIT {
            self.navigation.back.remove(0);
        }
        self.navigation.back.push(previous);
        self.navigation.forward.clear();
        self.navigation.restore = None;
    }

    /// Tab changes are new locations in this snapshot, not a new history scope.
    pub(crate) fn navigate_mode(&mut self, mode: BriefingMode) {
        if self.mode == mode && !self.navigation.detail {
            return;
        }
        let previous = self.destination();
        self.mode = mode;
        self.navigation.detail = false;
        self.reset_reviewed_page();
        self.compact_detail = false;
        self.return_focus = None;
        self.list_scroll = 0.0;
        self.event_scroll = 0.0;
        self.evidence_scroll = 0.0;
        self.select_first_in_view();
        self.record_destination(previous);
        let tab = match mode {
            BriefingMode::Overview => "briefing-overview",
            BriefingMode::Following => "briefing-following",
        };
        self.navigation.restore = Some((Some(tab.into()), 0.0, self.detail_viewport, false));
    }

    pub(crate) fn reviewed_next(&mut self) {
        let (page, pages) = self.current_page();
        if page + 1 < pages {
            self.navigate_reviewed_page(page + 1);
        }
    }

    pub(crate) fn reviewed_previous(&mut self) {
        let (page, _) = self.current_page();
        if page > 0 {
            self.navigate_reviewed_page(page - 1);
        }
    }

    fn navigate_reviewed_page(&mut self, page: usize) {
        let previous = self.destination();
        self.reviewed_page_index = page;
        self.reset_list_destination();
        self.record_destination(previous);
    }

    pub(crate) fn navigate_report_page(&mut self, next: bool) {
        if !next && self.report_offset == 0 {
            return;
        }
        let previous = self.destination();
        if next {
            self.report_next();
        } else {
            self.report_previous();
        }
        if self.report_offset != previous.report_offset {
            self.navigation.detail = false;
            self.compact_detail = false;
            self.return_focus = None;
            self.list_scroll = 0.0;
            self.event_scroll = 0.0;
            self.evidence_scroll = 0.0;
            self.close_evidence();
            self.record_destination(previous);
        }
    }

    fn reset_list_destination(&mut self) {
        self.navigation.detail = false;
        self.compact_detail = false;
        self.return_focus = None;
        self.list_scroll = 0.0;
        self.event_scroll = 0.0;
        self.evidence_scroll = 0.0;
        self.select_first_in_view();
    }

    pub(crate) fn navigate_event(&mut self, id: u64) {
        let previous = self.destination();
        self.select_event(id);
        if self.selected_event == Some(id) {
            if !previous.detail || previous.event != Some(id) {
                self.event_scroll = 0.0;
            }
            self.navigation.detail = true;
            self.record_destination(previous);
        }
    }

    pub(crate) fn navigate_update(&mut self, key: UpdateKey) {
        let previous = self.destination();
        self.select_update(key);
        if self.selected_update == Some(key) {
            if !previous.detail || previous.event != Some(key.event) {
                self.event_scroll = 0.0;
            }
            self.navigation.detail = true;
            self.record_destination(previous);
        }
    }

    /// The card supplies the list control to restore when its detail is opened.
    pub(crate) fn enter_navigation_detail(&mut self, key: String) {
        if !self.navigation.detail {
            let previous = self.destination();
            self.navigation.detail = true;
            self.record_destination(previous);
        }
        if let Some(list) = self.navigation.back.last_mut()
            && !list.detail
        {
            list.opener = Some(key.clone());
        }
        self.return_focus = Some(key);
        self.compact_detail = true;
    }

    pub(crate) fn show_evidence(&mut self, citation: Citation) {
        self.show_evidence_from(citation, None);
    }

    pub(crate) fn show_evidence_from(&mut self, citation: Citation, opener: Option<String>) {
        if self
            .loaded
            .snapshot
            .source(&citation, self.as_of_ms())
            .is_none()
        {
            return;
        }
        // The wide layout initially previews an event beside the list. Opening
        // evidence makes that preview an explicit event destination.
        if !self.navigation.detail && self.selected_event.is_some() {
            let list = self.destination();
            self.navigation.detail = true;
            self.record_destination(list);
        }
        let previous = self.destination();
        self.evidence_return = Some(EvidenceReturn {
            event: self.selected_event,
            update: self.selected_update,
            opener,
            offset: self.event_scroll,
            viewport: self.detail_viewport,
        });
        self.navigation.detail = true;
        self.restore_evidence = false;
        self.evidence_scroll = 0.0;
        self.evidence = Some(citation);
        self.link_notice = None;
        self.record_destination(previous);
    }

    fn valid_destination(&self, dest: &Destination) -> bool {
        if !dest.detail {
            return true;
        }
        let Some(event) = dest.event else {
            return false;
        };
        let Some(detail) = self
            .loaded
            .snapshot
            .detail(event, &self.reader, self.as_of_ms())
        else {
            return false;
        };
        dest.update
            .is_none_or(|key| detail.timeline.iter().any(|u| u.key == key))
            && dest.evidence.as_ref().is_none_or(|citation| {
                self.loaded
                    .snapshot
                    .source(citation, self.as_of_ms())
                    .is_some()
            })
    }

    pub(crate) fn can_navigate_back(&self) -> bool {
        self.navigation
            .back
            .iter()
            .rev()
            .any(|d| self.valid_destination(d))
    }

    pub(crate) fn is_navigation_detail(&self) -> bool {
        self.navigation.detail
    }

    pub(crate) fn can_navigate_forward(&self) -> bool {
        self.navigation
            .forward
            .iter()
            .rev()
            .any(|d| self.valid_destination(d))
    }

    /// Reader changes made in Overview can reorder a saved Following list.
    /// Resolve its selection against the current filtered page when restoring it.
    fn refresh_following_list(&self, dest: &mut Destination) {
        if dest.mode != BriefingMode::Following || dest.detail {
            return;
        }
        let page = self.following_page_at(dest.page);
        let card = page
            .cards
            .iter()
            .find(|c| Some(c.id) == dest.event)
            .or_else(|| page.cards.first());
        let update = card.map(|c| c.update.key);
        if dest.page != page.page || dest.update != update {
            dest.page = page.page;
            dest.event = card.map(|c| c.id);
            dest.update = update;
            dest.graph = GraphState::default();
            dest.event_scroll = 0.0;
            dest.list_scroll = 0.0;
            if dest.opener.is_some() {
                dest.opener = card.map(|c| card_focus_key("following", c));
                dest.reveal = card.is_some();
            }
        }
    }

    fn restore_destination(&mut self, mut dest: Destination) {
        self.refresh_following_list(&mut dest);
        let evidence_opener = self.evidence_return.as_ref().and_then(|saved| {
            (saved.event == dest.event && saved.update == dest.update)
                .then(|| saved.opener.clone())
                .flatten()
        });
        let (focus, offset) = if dest.evidence.is_some() {
            (Some("briefing-evidence-title".into()), dest.evidence_scroll)
        } else if dest.detail {
            (
                evidence_opener.or_else(|| Some("briefing-event-title".into())),
                dest.event_scroll,
            )
        } else {
            let tab = match dest.mode {
                BriefingMode::Overview => "briefing-overview",
                BriefingMode::Following => "briefing-following",
            };
            (
                dest.opener.clone().or_else(|| Some(tab.into())),
                dest.list_scroll,
            )
        };
        let returning_from_evidence = self.evidence.is_some()
            && dest.evidence.is_none()
            && dest.detail
            && self.selected_event == dest.event
            && self.selected_update == dest.update;
        let evidence_return = self.evidence_return.take();
        self.navigation.detail = dest.detail;
        self.mode = dest.mode;
        self.reviewed_page_index = dest.page;
        self.report_offset = dest.report_offset;
        self.selected_event = dest.event;
        self.selected_update = dest.update;
        self.graph = dest.graph;
        self.evidence = dest.evidence;
        self.evidence_return = if returning_from_evidence {
            evidence_return
        } else {
            dest.evidence_return
        };
        self.restore_evidence = returning_from_evidence;
        self.return_focus = dest.opener;
        self.list_scroll = dest.list_scroll;
        self.event_scroll = dest.event_scroll;
        self.evidence_scroll = dest.evidence_scroll;
        self.compact_detail = dest.detail;
        self.resize_detail_focus = None;
        self.link_notice = None;
        self.navigation.restore = Some((focus, offset, dest.viewport, dest.reveal));
    }

    pub(crate) fn navigate_back(&mut self) {
        while let Some(dest) = self.navigation.back.pop() {
            if self.valid_destination(&dest) {
                let current = self.destination();
                self.navigation.forward.push(current);
                self.restore_destination(dest);
                return;
            }
        }
    }

    pub(crate) fn navigate_forward(&mut self) {
        while let Some(dest) = self.navigation.forward.pop() {
            if self.valid_destination(&dest) {
                let current = self.destination();
                self.navigation.back.push(current);
                self.restore_destination(dest);
                return;
            }
        }
    }

    /// Escape from a compact detail always returns to the list.
    pub(crate) fn navigate_to_list(&mut self) {
        let opener = self.return_focus.clone();
        let list_scroll = self.list_scroll;
        let has_list = self
            .navigation
            .back
            .iter()
            .rev()
            .take_while(|d| d.mode == self.mode)
            .any(|d| !d.detail);
        if has_list {
            while self.navigation.detail && self.can_navigate_back() {
                self.navigate_back();
            }
        } else {
            let current = self.destination();
            self.navigation.detail = false;
            self.close_evidence();
            self.select_first_in_view();
            self.compact_detail = false;
            self.navigation.forward.clear();
            self.navigation.forward.push(current);
        }
        if let Some(opener) = opener {
            self.return_focus = Some(opener);
        }
        self.list_scroll = list_scroll;
        self.navigation.restore = None;
        self.compact_detail = false;
    }

    pub(crate) fn return_from_evidence(&mut self) {
        if self.evidence.is_none() {
            return;
        }
        let current = self.destination();
        if self.navigation.back.last().is_some_and(|dest| {
            dest.detail
                && dest.evidence.is_none()
                && dest.event == self.selected_event
                && dest.update == self.selected_update
        }) {
            self.navigation.back.pop();
            self.navigation.forward.push(current);
        } else {
            self.navigation = History {
                detail: self.selected_event.is_some(),
                ..History::default()
            };
        }
        // Keep the live selection and viewport. The event view restores the
        // opener after it mounts, including when the selection changed.
        self.evidence = None;
        self.link_notice = None;
        self.restore_evidence = true;
    }

    pub(crate) fn has_navigation_restore(&self) -> bool {
        self.navigation.restore.is_some()
    }

    /// Consume after navigation so the view can restore the mounted control.
    pub(crate) fn take_navigation_restore(&mut self) -> Option<(Option<String>, f64, bool)> {
        let (focus, offset, viewport, reveal) = self.navigation.restore.take()?;
        let resized = reveal
            || viewport
                .iter()
                .zip(self.detail_viewport)
                .any(|(old, current)| (old - current).abs() > 0.5);
        Some((focus, offset, resized))
    }

    pub(crate) fn take_evidence_return(&mut self) -> Option<(Option<String>, f64, bool)> {
        if !std::mem::take(&mut self.restore_evidence) {
            return None;
        }
        let saved = self.evidence_return.take()?;
        if saved.event == self.selected_event && saved.update == self.selected_update {
            let resized = saved
                .viewport
                .iter()
                .zip(self.detail_viewport)
                .any(|(old, current)| (old - current).abs() > 0.5);
            Some((saved.opener, saved.offset, resized))
        } else {
            Some((None, 0.0, false))
        }
    }
}
