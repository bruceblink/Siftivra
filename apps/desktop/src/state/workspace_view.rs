use crate::feed::{ALL_SOURCES, FeedStatus, fixture_sources};

use super::{FEED_ROW_HEIGHT, State, Workspace, WorkspaceFeedView};

impl State {
    /// Keeps the shared article list scoped to the History workspace.
    pub(crate) fn prepare_workspace_transition(&mut self, workspace: Workspace) {
        match (self.workspace, workspace) {
            (Workspace::History, Workspace::History) => {}
            (Workspace::History, _) => self.leave_history_workspace(),
            (_, Workspace::History) => self.enter_history_workspace(),
            _ => {
                self.restore_remote_status_after_cancellation();
                self.reset_workspace_selection();
            }
        }
    }

    fn enter_history_workspace(&mut self) {
        self.history_return_view = Some(self.take_workspace_feed_view());
        self.reset_workspace_feed_view();
        self.clear_history_results();
        self.use_local_reading_scope();
    }

    fn leave_history_workspace(&mut self) {
        self.clear_history_results();
        if let Some(view) = self.history_return_view.take() {
            self.reset_workspace_selection();
            self.restore_workspace_feed_view(view);
        } else {
            self.reset_workspace_feed_view();
            self.source_options = fixture_sources();
            self.use_local_reading_scope();
        }
    }

    fn take_workspace_feed_view(&mut self) -> WorkspaceFeedView {
        self.restore_remote_status_after_cancellation();
        let status = std::mem::replace(&mut self.status, FeedStatus::Idle);
        WorkspaceFeedView {
            items: std::mem::take(&mut self.feed_items),
            source_options: std::mem::take(&mut self.source_options),
            selected_source: std::mem::replace(&mut self.selected_source, ALL_SOURCES.to_owned()),
            status,
            refreshed: std::mem::take(&mut self.refreshed),
            reading_scope: self.reading_scope.clone(),
        }
    }

    fn restore_remote_status_after_cancellation(&mut self) {
        if matches!(
            self.status,
            FeedStatus::RemoteLoading | FeedStatus::RemoteSourcesLoading
        ) {
            self.status = self
                .remote_previous_status
                .take()
                .unwrap_or(FeedStatus::Idle);
        } else {
            self.remote_previous_status = None;
        }
    }

    fn restore_workspace_feed_view(&mut self, view: WorkspaceFeedView) {
        self.feed_items = view.items;
        self.source_options = view.source_options;
        self.selected_source = view.selected_source;
        self.status = view.status;
        self.refreshed = view.refreshed;
        self.reading_scope = view.reading_scope;
    }

    fn reset_workspace_feed_view(&mut self) {
        self.feed_items.clear();
        self.source_options.clear();
        self.selected_source = ALL_SOURCES.to_owned();
        self.status = FeedStatus::Idle;
        self.refreshed = false;
        self.reset_workspace_selection();
    }

    fn reset_workspace_selection(&mut self) {
        self.selected_item = None;
        self.feed_scroll_anchor = None;
        self.feed_scroll_anchor_id = None;
        self.feed_scroll_offset = 0.0;
        self.feed_scroll_viewport_height = FEED_ROW_HEIGHT;
        self.feed_scroll_scope.clear();
    }
}
