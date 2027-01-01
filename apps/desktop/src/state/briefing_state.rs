use super::State;
use crate::briefing::{BriefingDay, BriefingMode};
use siftivra_core::briefing::{BriefingFilter, UpdateKey};
use siftivra_core::evidence::Citation;

impl State {
    /// Rune applies scenes after initialization and before setup.
    pub(crate) fn initial() -> Self {
        let mut state = Self {
            briefing_open: true,
            ..Self::default()
        };
        state.briefing.configure_from_env();
        state
    }

    pub(crate) fn open_briefing(&mut self) {
        self.utility_panel = None;
        self.briefing_open = true;
    }

    pub(crate) fn close_briefing(&mut self) {
        self.briefing_open = false;
        self.briefing.compact_detail = false;
        self.briefing.return_focus = None;
        self.briefing.resize_detail_focus = None;
        self.briefing.filters_open = false;
        self.briefing.controls_open = false;
        self.briefing.close_evidence();
        self.briefing.reset_navigation();
    }

    pub(crate) fn briefing_show_overview(&mut self) {
        self.briefing.mode = BriefingMode::Overview;
        self.reset_briefing_list_position();
        self.briefing.clear_selection();
    }

    pub(crate) fn briefing_show_following(&mut self) {
        self.briefing.mode = BriefingMode::Following;
        self.reset_briefing_list_position();
        self.briefing.clear_selection();
    }

    pub(crate) fn briefing_select_event(&mut self, id: u64) {
        self.briefing.navigate_event(id);
    }

    pub(crate) fn briefing_select_update(&mut self, key: UpdateKey) {
        self.briefing.navigate_update(key);
    }

    pub(crate) fn briefing_can_go_back(&self) -> bool {
        self.briefing.can_navigate_back()
    }

    pub(crate) fn briefing_can_go_forward(&self) -> bool {
        self.briefing.can_navigate_forward()
    }

    pub(crate) fn briefing_go_back(&mut self) {
        self.briefing.navigate_back();
    }

    pub(crate) fn briefing_go_forward(&mut self) {
        self.briefing.navigate_forward();
    }

    pub(crate) fn briefing_follow(&mut self, id: u64) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        self.briefing.follow(id);
    }

    pub(crate) fn briefing_pause(&mut self, id: u64) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        let previous = self.briefing.follow_state(id);
        self.briefing.pause(id);
        if self.briefing.mode == BriefingMode::Following
            && previous != self.briefing.follow_state(id)
        {
            self.briefing.invalidate_navigation();
        }
    }

    pub(crate) fn briefing_unfollow(&mut self, id: u64) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        self.briefing.unfollow(id);
    }

    pub(crate) fn briefing_acknowledge(&mut self, key: UpdateKey) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        self.briefing.acknowledge(key);
    }

    pub(crate) fn briefing_show_evidence(&mut self, citation: Citation) {
        self.briefing.show_evidence(citation);
    }

    pub(crate) fn briefing_show_evidence_from(&mut self, citation: Citation, opener: String) {
        self.briefing.show_evidence_from(citation, Some(opener));
    }

    pub(crate) fn briefing_close_evidence(&mut self) {
        self.briefing.return_from_evidence();
    }

    pub(crate) fn briefing_set_day(&mut self, day: BriefingDay) {
        self.briefing.set_day(day);
    }

    pub(crate) fn briefing_set_personalization(&mut self, enabled: bool) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        self.briefing.set_personalization(enabled);
    }

    pub(crate) fn briefing_preview_topic(&mut self) {
        if self.pending_quit == super::PendingQuitState::Idle {
            self.briefing.preview_topic();
        }
    }

    pub(crate) fn briefing_save_topic(&mut self) {
        if self.pending_quit == super::PendingQuitState::Idle {
            self.briefing.save_topic();
        }
    }

    pub(crate) fn briefing_pause_topic(&mut self, id: u64, paused: bool) {
        if self.pending_quit == super::PendingQuitState::Idle {
            self.briefing.pause_topic(id, paused);
        }
    }

    pub(crate) fn briefing_remove_topic(&mut self, id: u64) {
        if self.pending_quit == super::PendingQuitState::Idle {
            self.briefing.remove_topic(id);
        }
    }

    pub(crate) fn briefing_reset_topics(&mut self) {
        if self.pending_quit == super::PendingQuitState::Idle {
            self.briefing.reset_topics();
        }
    }

    pub(crate) fn request_briefing_import(&mut self, path: std::path::PathBuf) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        self.briefing.request_import(path);
    }

    pub(crate) fn request_briefing_profile(&mut self, path: std::path::PathBuf, create: bool) {
        if self.pending_quit != super::PendingQuitState::Idle {
            return;
        }
        self.briefing.request_profile(path, create);
    }

    pub(crate) fn briefing_toggle_controls(&mut self) {
        self.briefing.controls_open = !self.briefing.controls_open;
    }

    pub(crate) fn briefing_toggle_filters(&mut self) {
        self.briefing.filters_open = !self.briefing.filters_open;
    }

    pub(crate) fn briefing_toggle_coverage(&mut self) {
        self.briefing.coverage_open = !self.briefing.coverage_open;
    }

    fn reset_briefing_list_position(&mut self) {
        self.briefing.reset_reviewed_page();
        self.briefing.compact_detail = false;
        self.briefing.return_focus = None;
        self.briefing.list_scroll = 0.0;
    }

    pub(crate) fn briefing_enter_detail(&mut self, key: String) {
        self.briefing.enter_navigation_detail(key);
    }

    pub(crate) fn briefing_back_to_list(&mut self) {
        self.briefing.navigate_to_list();
    }

    pub(crate) fn briefing_record_list_scroll(&mut self, offset: f64) {
        if offset.is_finite() {
            self.briefing.list_scroll = offset.max(0.0);
        }
    }

    pub(crate) fn briefing_set_filter(&mut self, filter: BriefingFilter) {
        self.briefing.set_filter(filter);
    }

    pub(crate) fn briefing_report_next(&mut self) {
        self.briefing.reset_navigation();
        self.briefing.report_next();
    }

    pub(crate) fn briefing_report_previous(&mut self) {
        self.briefing.reset_navigation();
        self.briefing.report_previous();
    }

    pub(crate) fn briefing_reviewed_next(&mut self) {
        self.briefing.reviewed_next();
    }

    pub(crate) fn briefing_reviewed_previous(&mut self) {
        self.briefing.reviewed_previous();
    }

    pub(crate) fn retry_briefing_save(&mut self) {
        self.briefing.retry_save();
        if let super::PendingQuitState::DecisionRequired { reason } = self.pending_quit
            && self.briefing.has_pending_save()
        {
            self.reset_quit_admission_deadline();
            self.pending_quit = super::PendingQuitState::Saving {
                reason,
                quit_reissue_sent: false,
            };
        }
    }

    pub(crate) fn briefing_keep_session_only(&mut self) {
        if self.pending_quit == super::PendingQuitState::Idle {
            self.briefing.keep_session_only();
        }
    }

    pub(crate) fn briefing_scene(state: &mut Self) {
        state.briefing = Default::default();
        state.open_briefing();
    }

    pub(crate) fn briefing_following_scene(state: &mut Self) {
        Self::briefing_scene(state);
        state.briefing_follow(crate::briefing::SAMPLE_EVENT);
        state.briefing_follow(2);
        state.briefing_show_following();
    }

    pub(crate) fn briefing_correction_scene(state: &mut Self) {
        Self::briefing_scene(state);
        state.briefing_set_day(BriefingDay::Yesterday);
        state.briefing_select_event(crate::briefing::SAMPLE_EVENT);
        state.briefing.mark_selected_sample_seen();
        state.briefing_set_day(BriefingDay::Today);
        state.briefing_select_event(crate::briefing::SAMPLE_EVENT);
    }

    pub(crate) fn briefing_evidence_scene(state: &mut Self) {
        Self::briefing_scene(state);
        if let Some(detail) = state.briefing.selected_detail()
            && let Some(evidence) = detail.card.update.evidence.first()
        {
            state.briefing_show_evidence(evidence.citation.clone());
        }
    }

    pub(crate) fn briefing_trend_scene(state: &mut Self) {
        Self::briefing_scene(state);
        state.briefing_select_event(4);
    }
}
