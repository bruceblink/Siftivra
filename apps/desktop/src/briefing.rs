//! Local briefing data and reader state. Import is explicit and never starts network IO.

mod controller;
mod detail_views;
mod input;
mod local_feed;
mod profile;
mod sample;
#[cfg(test)]
mod tests;
mod worker;

pub(crate) use detail_views::{GraphSelection, GraphState, TimelineOrder};
pub(crate) use input::load_file;
pub(crate) use sample::SAMPLE_EVENT;
use siftivra_core::briefing::{
    BriefingFilter, EventDetail, FilterOptions, FollowState, FollowingPage, Reader, ReviewedPage,
    Snapshot, SourceText, UpdateKey,
};
use siftivra_core::evidence::Citation;
pub(crate) use worker::BriefingWorker;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BriefingDay {
    Yesterday,
    Today,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BriefingMode {
    Overview,
    Following,
}

/// The event control and viewport that opened an evidence record.
pub(crate) struct EvidenceReturn {
    pub(crate) event: Option<u64>,
    pub(crate) update: Option<UpdateKey>,
    pub(crate) opener: Option<String>,
    pub(crate) offset: f64,
    viewport: [f32; 2],
}

pub(crate) struct LoadedBriefing {
    pub(crate) dataset: String,
    pub(crate) snapshot: Snapshot,
    pub(crate) example: bool,
    pub(crate) as_of_ms: u64,
}

impl LoadedBriefing {
    fn scope(&self) -> String {
        format!(
            "{}:{}",
            if self.example { "example" } else { "local" },
            self.dataset
        )
    }
}

pub(crate) struct BriefingState {
    loaded: LoadedBriefing,
    reader: Reader,
    pub(crate) mode: BriefingMode,
    pub(crate) day: BriefingDay,
    pub(crate) selected_event: Option<u64>,
    pub(crate) selected_update: Option<UpdateKey>,
    pub(crate) timeline_order: TimelineOrder,
    pub(crate) graph: GraphState,
    evidence: Option<Citation>,
    evidence_return: Option<EvidenceReturn>,
    restore_evidence: bool,
    pub(crate) event_scroll: f64,
    pub(crate) evidence_scroll: f64,
    pub(crate) resize_detail_focus: Option<String>,
    detail_viewport: [f32; 2],
    pub(crate) is_example: bool,
    pub(crate) source_label: String,
    pub(crate) persistence_label: String,
    pub(crate) error: Option<String>,
    pub(crate) import_notice: Option<String>,
    pub(crate) link_notice: Option<String>,
    pub(crate) profile_notice: Option<String>,
    pub(crate) controls_open: bool,
    pub(crate) filters_open: bool,
    pub(crate) coverage_open: bool,
    pub(crate) compact_detail: bool,
    /// Current responsive layout, updated when the view branch mounts.
    pub(crate) compact_layout: bool,
    pub(crate) return_focus: Option<String>,
    pub(crate) list_scroll: f64,
    pub(crate) filter: BriefingFilter,
    pub(crate) worker: Option<BriefingWorker>,
    profile_path: Option<std::path::PathBuf>,
    notify: Option<std::sync::Arc<dyn Fn() + Send + Sync>>,
    profile_ready: bool,
    save_revision: u64,
    confirmed_revision: u64,
    failed_revision: Option<u64>,
    failed_profile: Option<(std::path::PathBuf, String)>,
    pending_profile: Option<(std::path::PathBuf, String, bool)>,
    import_pending: bool,
    report_offset: usize,
    reviewed_page_index: usize,
}

impl Default for BriefingState {
    fn default() -> Self {
        Self::new(sample::example())
    }
}

impl BriefingState {
    pub(crate) fn new(loaded: LoadedBriefing) -> Self {
        let is_example = loaded.example;
        let source_label = if loaded.dataset.starts_with("rss.") {
            "Local RSS / Atom · unreviewed article titles".to_owned()
        } else if is_example {
            "Offline example · fictional sources".to_owned()
        } else {
            "Local authorized snapshot".to_owned()
        };
        let mut state = Self {
            loaded,
            reader: Reader::default(),
            mode: BriefingMode::Overview,
            day: BriefingDay::Today,
            selected_event: None,
            selected_update: None,
            timeline_order: TimelineOrder::default(),
            graph: GraphState::default(),
            evidence: None,
            evidence_return: None,
            restore_evidence: false,
            event_scroll: 0.0,
            evidence_scroll: 0.0,
            resize_detail_focus: None,
            detail_viewport: [0.0; 2],
            is_example,
            source_label,
            persistence_label: "Session only".to_owned(),
            error: None,
            import_notice: None,
            link_notice: None,
            profile_notice: None,
            controls_open: false,
            filters_open: false,
            coverage_open: false,
            compact_detail: false,
            compact_layout: false,
            return_focus: None,
            list_scroll: 0.0,
            filter: BriefingFilter::default(),
            worker: None,
            profile_path: None,
            notify: None,
            profile_ready: true,
            save_revision: 0,
            confirmed_revision: 0,
            failed_revision: None,
            failed_profile: None,
            pending_profile: None,
            import_pending: false,
            report_offset: 0,
            reviewed_page_index: 0,
        };
        state.select_first();
        state
    }

    pub(crate) fn as_of_ms(&self) -> u64 {
        if self.is_example {
            sample::as_of(self.day)
        } else {
            self.loaded.as_of_ms
        }
    }

    /// Local feed imports reserve the `rss.` dataset prefix. JSON snapshots
    /// reject that prefix so their coverage cannot be mistaken for a parsed feed.
    pub(crate) fn is_local_feed(&self) -> bool {
        self.loaded.dataset.starts_with("rss.")
    }

    #[cfg(test)]
    pub(crate) fn overview(&self) -> siftivra_core::briefing::Overview {
        self.loaded
            .snapshot
            .overview_filtered(self.as_of_ms(), 20, &self.filter)
    }

    #[cfg(test)]
    pub(crate) fn following(&self) -> Vec<siftivra_core::briefing::EventCard> {
        self.loaded
            .snapshot
            .following_filtered(&self.reader, self.as_of_ms(), 20, &self.filter)
    }

    pub(crate) fn reviewed_page(&self) -> ReviewedPage {
        self.loaded.snapshot.overview_page(
            self.as_of_ms(),
            &self.filter,
            self.reviewed_page_index,
            20,
        )
    }

    pub(crate) fn following_page(&self) -> FollowingPage {
        self.loaded.snapshot.following_page(
            &self.reader,
            self.as_of_ms(),
            &self.filter,
            self.reviewed_page_index,
            20,
        )
    }

    pub(crate) fn reset_reviewed_page(&mut self) {
        self.reviewed_page_index = 0;
    }

    pub(crate) fn reviewed_next(&mut self) {
        let (page, pages) = self.current_page();
        if page + 1 < pages {
            self.reviewed_page_index = page + 1;
            self.reset_page_view();
        }
    }

    pub(crate) fn reviewed_previous(&mut self) {
        let (page, _) = self.current_page();
        self.reviewed_page_index = page.saturating_sub(1);
        self.reset_page_view();
    }

    fn current_page(&self) -> (usize, usize) {
        match self.mode {
            BriefingMode::Overview => {
                let p = self.reviewed_page();
                (p.page, p.pages)
            }
            BriefingMode::Following => {
                let p = self.following_page();
                (p.page, p.pages)
            }
        }
    }

    fn reset_page_view(&mut self) {
        self.compact_detail = false;
        self.return_focus = None;
        self.list_scroll = 0.0;
        self.select_first();
    }

    pub(crate) fn filter_options(&self) -> FilterOptions {
        match self.mode {
            BriefingMode::Overview => self.loaded.snapshot.overview_options(self.as_of_ms()),
            BriefingMode::Following => self
                .loaded
                .snapshot
                .following_options(&self.reader, self.as_of_ms()),
        }
    }

    pub(crate) fn set_filter(&mut self, filter: BriefingFilter) {
        self.filter = filter;
        self.report_offset = 0;
        self.reset_reviewed_page();
        self.compact_detail = false;
        self.return_focus = None;
        self.list_scroll = 0.0;
        self.select_first();
    }

    pub(crate) fn selected_detail(&self) -> Option<EventDetail> {
        self.loaded
            .snapshot
            .detail(self.selected_event?, &self.reader, self.as_of_ms())
    }

    pub(crate) fn selected_evidence(&self) -> Option<&SourceText> {
        let citation = self.evidence.as_ref()?;
        self.loaded.snapshot.source(citation, self.as_of_ms())
    }

    pub(crate) fn follow_state(&self, id: u64) -> Option<FollowState> {
        self.reader.follow_state(id)
    }

    pub(crate) fn personalization_enabled(&self) -> bool {
        self.reader.enabled()
    }

    pub(crate) fn configure_from_env(&mut self) {
        if let Some(path) = std::env::var_os("SIFTIVRA_BRIEFING_INPUT") {
            let path = std::path::PathBuf::from(path);
            let result = if path.is_absolute() {
                load_file(&path)
            } else {
                Err("Expected an absolute input path")
            };
            match result {
                Ok(loaded) => self.replace_loaded(loaded),
                Err(error) => {
                    self.error = Some(format!(
                        "Local input could not be loaded: {error}. Showing the fictional example."
                    ));
                    self.persistence_label =
                        "Session only · requested input was unavailable".into();
                    return;
                }
            }
        }
        if let Some(path) = std::env::var_os("SIFTIVRA_BRIEFING_PROFILE") {
            let path = std::path::PathBuf::from(path);
            if path.is_absolute() {
                self.profile_path = Some(path);
                self.profile_ready = false;
                self.persistence_label = "Opening local profile…".into();
            } else {
                self.persistence_label = "Session only · profile path must be absolute".into();
            }
        }
    }

    fn select_first(&mut self) {
        self.graph = GraphState::default();
        self.resize_detail_focus = None;
        let first = match self.mode {
            BriefingMode::Overview => {
                let page = self.reviewed_page();
                self.reviewed_page_index = page.page;
                let overview = page.overview;
                overview
                    .corrections
                    .first()
                    .or(overview.changes.first())
                    .or(overview.trends.first())
                    .map(|c| c.update.key)
                    .or_else(|| self.report_page().cards.first().map(|c| c.update.key))
            }
            BriefingMode::Following => {
                let page = self.following_page();
                self.reviewed_page_index = page.page;
                page.cards.first().map(|c| c.update.key)
            }
        };
        self.selected_event = first.map(|k| k.event);
        self.selected_update = first;
        self.close_evidence();
    }

    pub(crate) fn clear_selection(&mut self) {
        self.select_first();
    }

    pub(crate) fn select_event(&mut self, id: u64) {
        if self
            .loaded
            .snapshot
            .detail(id, &self.reader, self.as_of_ms())
            .is_some()
        {
            self.graph = GraphState::default();
            self.selected_event = Some(id);
            self.close_evidence();
            self.selected_update = self.selected_detail().map(|d| d.card.update.key);
        }
    }

    pub(crate) fn select_update(&mut self, key: UpdateKey) {
        if let Some(detail) = self
            .loaded
            .snapshot
            .detail(key.event, &self.reader, self.as_of_ms())
            && detail.timeline.iter().any(|u| u.key == key)
        {
            self.graph = GraphState::default();
            self.selected_event = Some(key.event);
            self.selected_update = Some(key);
            self.close_evidence();
        }
    }

    pub(crate) fn set_day(&mut self, day: BriefingDay) {
        if self.is_example {
            self.day = day;
            self.reset_reviewed_page();
            self.compact_detail = false;
            self.return_focus = None;
            self.list_scroll = 0.0;
            self.select_first();
        }
    }

    fn can_change_reader(&mut self) -> bool {
        if self.import_pending {
            self.error =
                Some("Wait for the local import to finish before changing progress.".into());
            return false;
        }
        if self.profile_ready {
            return true;
        }
        self.error = Some("The local profile is still opening. Try again when it is ready.".into());
        false
    }

    pub(crate) fn follow(&mut self, id: u64) {
        if !self.can_change_reader() {
            return;
        }
        if self
            .loaded
            .snapshot
            .detail(id, &self.reader, self.as_of_ms())
            .is_none()
        {
            self.error = Some("This event is unavailable in the current snapshot.".into());
        } else if !self.reader.enabled() {
            self.error = Some("Turn on personalization before following an event.".into());
        } else if self.reader.follow(id) {
            self.save_reader();
        } else {
            self.error =
                Some("The follow limit has been reached. Unfollow an event to continue.".into());
        }
    }

    pub(crate) fn pause(&mut self, id: u64) {
        if self.can_change_reader() && self.reader.pause(id) {
            self.save_reader();
        }
    }

    pub(crate) fn unfollow(&mut self, id: u64) {
        if self.can_change_reader() && self.reader.unfollow(id) {
            self.save_reader();
            if self.mode == BriefingMode::Following {
                self.compact_detail = false;
                self.return_focus = None;
                self.select_first();
            }
        }
    }

    pub(crate) fn acknowledge(&mut self, key: UpdateKey) {
        let cutoff = self.as_of_ms();
        if !self.can_change_reader() {
            return;
        }
        if self
            .loaded
            .snapshot
            .mark_seen(&mut self.reader, key, cutoff)
        {
            self.save_reader();
            if self.mode == BriefingMode::Following && self.selected_update == Some(key) {
                let page = self.following_page();
                if let Some(card) = page.cards.iter().find(|card| card.id == key.event) {
                    self.selected_update = Some(card.update.key);
                    self.close_evidence();
                } else {
                    self.select_first();
                }
            }
        } else {
            self.error = Some("This update could not be marked reviewed. It may be unavailable or the progress limit may be reached.".into());
        }
    }

    pub(crate) fn set_personalization(&mut self, enabled: bool) {
        if self.can_change_reader() {
            self.reader.set_personalization(enabled);
            self.save_reader();
            if self.mode == BriefingMode::Following {
                self.compact_detail = false;
                self.return_focus = None;
                self.select_first();
            }
        }
    }

    pub(crate) fn show_evidence(&mut self, citation: Citation) {
        self.show_evidence_from(citation, None);
    }

    pub(crate) fn show_evidence_from(&mut self, citation: Citation, opener: Option<String>) {
        if self
            .loaded
            .snapshot
            .source(&citation, self.as_of_ms())
            .is_some()
        {
            self.evidence_return = Some(EvidenceReturn {
                event: self.selected_event,
                update: self.selected_update,
                opener,
                offset: self.event_scroll,
                viewport: self.detail_viewport,
            });
            self.restore_evidence = false;
            self.evidence_scroll = 0.0;
            self.evidence = Some(citation);
            self.link_notice = None;
        }
    }

    pub(crate) fn close_evidence(&mut self) {
        self.evidence = None;
        self.evidence_return = None;
        self.restore_evidence = false;
        self.link_notice = None;
    }

    /// Restore only after the event content mounts again. A changed selection
    /// cannot reuse a control or scroll position from the previous update.
    pub(crate) fn return_from_evidence(&mut self) {
        if self.evidence.take().is_none() {
            return;
        }
        self.link_notice = None;
        self.restore_evidence = true;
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

    pub(crate) fn record_detail_viewport(&mut self, width: f32, height: f32) {
        self.detail_viewport = [width, height];
    }

    pub(crate) fn record_event_scroll(&mut self, offset: f64) {
        if offset.is_finite() {
            if self.evidence.is_some() {
                self.evidence_scroll = offset.max(0.0);
            } else if !self.restore_evidence {
                self.event_scroll = offset.max(0.0);
            }
        }
    }

    pub(crate) fn mark_selected_sample_seen(&mut self) {
        if let Some(detail) = self.selected_detail() {
            self.acknowledge(detail.card.update.key);
        }
    }

    fn replace_loaded(&mut self, loaded: LoadedBriefing) {
        let same_dataset = self.loaded.scope() == loaded.scope();
        self.loaded = loaded;
        self.is_example = self.loaded.example;
        self.source_label = if self.loaded.dataset.starts_with("rss.") {
            "Local RSS / Atom · unreviewed article titles".into()
        } else if self.is_example {
            "Offline example · fictional sources".into()
        } else {
            "Local authorized snapshot".into()
        };
        self.day = BriefingDay::Today;
        self.mode = BriefingMode::Overview;
        self.report_offset = 0;
        self.reset_reviewed_page();
        self.filter = BriefingFilter::default();
        self.compact_detail = false;
        self.return_focus = None;
        self.list_scroll = 0.0;
        if !same_dataset {
            self.reader = Reader::default();
            if self.profile_path.take().is_some() {
                self.profile_ready = true;
                self.persistence_label =
                    "Session only · imported dataset differs from the open profile".into();
                if let Some(worker) = &self.worker {
                    worker.deactivate();
                }
            }
        }
        self.select_first();
    }
}
