use crate::feed::{ALL_SOURCES, FeedStatus, fixture_sources};

use super::{FEED_ROW_HEIGHT, State, Workspace, WorkspaceFeedView};
use siftivra_core::virtual_feed::ScrollAnchor;

/// Selection and scroll position belonging to one displayed workspace snapshot.
pub(super) struct WorkspaceSelection {
    item: Option<String>,
    anchor: Option<ScrollAnchor>,
    anchor_id: Option<String>,
    offset: f64,
    viewport_height: f64,
    scope: String,
}

impl State {
    pub(crate) fn set_workspace(&mut self, workspace: Workspace) {
        if self.workspace == Workspace::Discover && workspace != Workspace::Discover {
            self.restore_discover_mock_context();
        }
        let leaving_discover =
            self.workspace == Workspace::Discover && workspace == Workspace::Feed;
        if self.workspace != workspace {
            self.clear_feed_new_items();
            self.feed_column_menu_open = false;
            self.feed_type_menu_open = false;
            self.cancel_remote_refresh();
            self.cancel_crawler_refresh();
            let restored_feed =
                self.workspace == Workspace::Discover && self.restore_discover_return_view();
            if restored_feed && workspace == Workspace::Feed {
                self.workspace = workspace;
                if self.crawler_fixture.is_some() {
                    // Keep the saved display visible while the synthetic scene refreshes.
                    let selected_source = self.selected_source.clone();
                    self.refresh_crawler_fixture(true);
                    self.selected_source = selected_source;
                }
                return;
            }
            if workspace == Workspace::Discover && self.workspace != Workspace::History {
                self.save_discover_return_view();
            }
            self.prepare_workspace_transition(workspace);
            if workspace == Workspace::Discover {
                self.save_discover_return_view();
            }
            self.workspace = workspace;
            if restored_feed {
                return;
            }
        }
        if leaving_discover {
            self.refresh_fixture();
        }
    }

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
            displayed_source_catalog: self.displayed_source_catalog.take(),
            selected_source: std::mem::replace(&mut self.selected_source, ALL_SOURCES.to_owned()),
            status,
            refreshed: std::mem::take(&mut self.refreshed),
            displayed_feed_time_range: self.displayed_feed_time_range,
            selection: self.workspace_selection(),
            reading_scope: self.reading_scope.clone(),
            retained_feed_source_fallback: self.retained_feed_source_fallback,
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

    pub(super) fn restore_workspace_feed_view(&mut self, view: WorkspaceFeedView) {
        self.feed_items = view.items;
        self.source_options = view.source_options;
        self.displayed_source_catalog = view.displayed_source_catalog;
        self.selected_source = view.selected_source;
        self.status = view.status;
        self.refreshed = view.refreshed;
        self.displayed_feed_time_range = view.displayed_feed_time_range;
        self.use_reading_scope(view.reading_scope);
        self.retained_feed_source_fallback = view.retained_feed_source_fallback;
        self.restore_workspace_selection(view.selection);
    }

    fn workspace_selection(&self) -> WorkspaceSelection {
        WorkspaceSelection {
            item: self.selected_item.clone(),
            anchor: self.feed_scroll_anchor,
            anchor_id: self.feed_scroll_anchor_id.clone(),
            offset: self.feed_scroll_offset,
            viewport_height: self.feed_scroll_viewport_height,
            scope: self.feed_scroll_scope.clone(),
        }
    }

    fn restore_workspace_selection(&mut self, selection: WorkspaceSelection) {
        self.feed_scroll_restore = None;
        self.selected_item = selection.item;
        self.feed_scroll_anchor = selection.anchor;
        self.feed_scroll_anchor_id = selection.anchor_id;
        self.feed_scroll_offset = selection.offset;
        self.feed_scroll_viewport_height = selection.viewport_height;
        self.feed_scroll_scope = selection.scope;
    }

    /// Preserve the displayed Feed while Discover shows its separate local sample.
    pub(super) fn save_discover_return_view(&mut self) {
        if self.status == FeedStatus::Idle
            && self.feed_items.is_empty()
            && self.remote_feed_endpoint.is_none()
            && self.remote_source_directory.is_none()
            && self.crawler_fixture.is_none()
        {
            return;
        }
        if self.discover_return_view.is_none() {
            let status = if matches!(
                self.status,
                FeedStatus::RemoteLoading | FeedStatus::RemoteSourcesLoading
            ) {
                self.remote_previous_status
                    .clone()
                    .unwrap_or(FeedStatus::Idle)
            } else {
                self.status.clone()
            };
            self.discover_return_view = Some(WorkspaceFeedView {
                items: self.feed_items.clone(),
                source_options: self.source_options.clone(),
                displayed_source_catalog: self.displayed_source_catalog.clone(),
                selected_source: self.selected_source.clone(),
                status,
                refreshed: self.refreshed,
                displayed_feed_time_range: self.displayed_feed_time_range,
                selection: self.workspace_selection(),
                reading_scope: self.reading_scope.clone(),
                retained_feed_source_fallback: self.retained_feed_source_fallback,
            });
        }
    }

    pub(super) fn restore_discover_return_view(&mut self) -> bool {
        let Some(view) = self.discover_return_view.take() else {
            return false;
        };
        self.restore_workspace_feed_view(view);
        true
    }

    fn reset_workspace_feed_view(&mut self) {
        self.retained_feed_source_fallback = false;
        self.feed_items.clear();
        self.source_options.clear();
        self.displayed_source_catalog = None;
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
        self.feed_scroll_restore = None;
        self.feed_scroll_viewport_height = FEED_ROW_HEIGHT;
        self.feed_scroll_scope.clear();
    }
}
