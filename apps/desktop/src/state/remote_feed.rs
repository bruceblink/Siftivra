use std::sync::mpsc::{self, TryRecvError};
use std::sync::{Arc, PoisonError};
use std::thread;

use rune::{TextEdit, Waker};
use siftivra_api::UreqTransport;
use siftivra_core::feed::FeedItem;

use crate::feed::{
    ALL_SOURCES, DEFAULT_REMOTE_SOURCE_ID, FeedStatus, REMOTE_BASE_URL_ENV, REMOTE_FEED_REQUEST_ID,
    REMOTE_SOURCES_REQUEST_ID, SourceOption, load_remote_items_for_source_with_transport,
    load_remote_sources_with_transport, source_options_for_items, validate_remote_base_url,
};
use crate::remote_feed_result::RemoteFeedResult;

use super::{RemotePayload, RemoteTransportControl, State, Workspace};

impl State {
    pub(crate) fn set_waker(&mut self, waker: Waker) {
        *self
            .remote_waker
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(waker.clone());
        if self.remote_result.is_some() {
            waker();
        }
    }

    pub(crate) fn begin_remote_refresh(&mut self) {
        self.activate_feed_workspace_for_remote_action();
        let source_id = if self.selected_source == ALL_SOURCES {
            DEFAULT_REMOTE_SOURCE_ID.to_owned()
        } else {
            self.selected_source.clone()
        };
        let mut transport = UreqTransport::new();
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_FEED_REQUEST_ID);
        self.begin_remote_refresh_with_control(
            move |base_url| {
                load_remote_items_for_source_with_transport(base_url, &source_id, &mut transport)
            },
            Some(control),
        );
    }

    #[cfg(test)]
    pub(crate) fn begin_remote_refresh_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&str) -> Result<Vec<FeedItem>, String> + Send + 'static,
    {
        self.begin_remote_refresh_with_control(
            move |base_url| loader(base_url).map(RemoteFeedResult::Complete),
            None,
        );
    }

    fn begin_remote_refresh_with_control<F>(
        &mut self,
        loader: F,
        control: Option<RemoteTransportControl>,
    ) where
        F: FnOnce(&str) -> Result<RemoteFeedResult, String> + Send + 'static,
    {
        self.activate_feed_workspace_for_remote_action();
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.remote_previous_status = None;
                self.refresh.cancel();
                self.status = FeedStatus::RemoteError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.remote_previous_status = None;
            self.status = FeedStatus::RemoteError("refresh sequence exhausted".into());
            return;
        };
        self.remember_remote_status_before_loading();
        let selected_source = self.selected_source.clone();
        let (sender, receiver) = mpsc::channel();
        self.remote_result = Some(receiver);
        self.remote_control = control;
        self.status = FeedStatus::RemoteLoading;
        let waker = Arc::clone(&self.remote_waker);
        thread::spawn(move || {
            let result = loader(&base_url);
            let _ = sender.send((
                ticket,
                RemotePayload::Feed {
                    base_url,
                    selected_source,
                    result,
                },
            ));
            if let Some(waker) = waker.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                waker();
            }
        });
    }

    pub(crate) fn begin_source_discovery(&mut self) {
        let mut transport = UreqTransport::new();
        let control = RemoteTransportControl::new(transport.clone(), REMOTE_SOURCES_REQUEST_ID);
        self.begin_source_discovery_with_control(
            move |base_url| load_remote_sources_with_transport(base_url, &mut transport),
            Some(control),
        );
    }

    #[cfg(test)]
    pub(crate) fn begin_source_discovery_with<F>(&mut self, loader: F)
    where
        F: FnOnce(&str) -> Result<Vec<SourceOption>, String> + Send + 'static,
    {
        self.begin_source_discovery_with_control(loader, None);
    }

    fn begin_source_discovery_with_control<F>(
        &mut self,
        loader: F,
        control: Option<RemoteTransportControl>,
    ) where
        F: FnOnce(&str) -> Result<Vec<SourceOption>, String> + Send + 'static,
    {
        self.activate_feed_workspace_for_remote_action();
        self.cancel_remote_refresh();
        let base_url = match validate_remote_base_url(&self.remote_base_url.text) {
            Ok(url) => url,
            Err(error) => {
                self.remote_previous_status = None;
                self.refresh.cancel();
                self.status = FeedStatus::RemoteSourcesError(error);
                return;
            }
        };
        let Some(ticket) = self.refresh.start() else {
            self.remote_previous_status = None;
            self.status = FeedStatus::RemoteSourcesError("refresh sequence exhausted".into());
            return;
        };
        self.remember_remote_status_before_loading();
        let (sender, receiver) = mpsc::channel();
        self.remote_result = Some(receiver);
        self.remote_control = control;
        self.status = FeedStatus::RemoteSourcesLoading;
        let waker = Arc::clone(&self.remote_waker);
        thread::spawn(move || {
            let result = loader(&base_url);
            let _ = sender.send((ticket, RemotePayload::Sources { base_url, result }));
            if let Some(waker) = waker.lock().unwrap_or_else(PoisonError::into_inner).clone() {
                waker();
            }
        });
    }

    fn activate_feed_workspace_for_remote_action(&mut self) {
        if self.workspace == Workspace::History {
            self.set_workspace(Workspace::Feed);
        }
    }

    fn remember_remote_status_before_loading(&mut self) {
        self.remote_previous_status = Some(match &self.status {
            FeedStatus::RemoteLoading | FeedStatus::RemoteSourcesLoading => self
                .remote_previous_status
                .take()
                .unwrap_or(FeedStatus::Idle),
            status => status.clone(),
        });
    }

    #[cfg(test)]
    pub(crate) fn apply_remote_result(&mut self, result: Result<RemoteFeedResult, String>) {
        self.apply_remote_result_in_reading_scope(result, self.reading_scope.clone());
    }

    fn apply_remote_result_in_reading_scope(
        &mut self,
        result: Result<RemoteFeedResult, String>,
        reading_scope: siftivra_core::reading::ReadingScope,
    ) {
        match result {
            Ok(RemoteFeedResult::Complete(items)) => {
                self.apply_complete_remote_feed(items, FeedStatus::RemoteRefreshed, reading_scope);
            }
            Ok(RemoteFeedResult::Stale(items)) => {
                self.apply_complete_remote_feed(items, FeedStatus::Stale, reading_scope);
            }
            Ok(RemoteFeedResult::Degraded(degraded)) => {
                self.status = FeedStatus::RemoteDegraded(degraded);
            }
            Err(error) => {
                self.status = FeedStatus::RemoteError(error);
            }
        }
    }

    fn apply_complete_remote_feed(
        &mut self,
        items: Vec<FeedItem>,
        status: FeedStatus,
        reading_scope: siftivra_core::reading::ReadingScope,
    ) {
        self.use_reading_scope(reading_scope);
        self.clear_history_results();
        self.feed_items = items;
        let previous_selection = self.selected_source.clone();
        let previous_sources = self.source_options.clone();
        let mut source_options = source_options_for_items(&self.feed_items);
        for source in &mut source_options {
            if let Some(previous) = previous_sources
                .iter()
                .find(|previous| previous.id == source.id)
            {
                source.name = previous.name.clone();
            }
        }
        self.source_options = source_options;
        self.selected_source = if previous_selection == ALL_SOURCES
            || self
                .source_options
                .iter()
                .any(|source| source.id == previous_selection)
        {
            previous_selection
        } else {
            ALL_SOURCES.to_owned()
        };
        self.refreshed = false;
        self.status = status;
        self.restore_feed_scroll_after_items_change();
        self.retain_selected_item();
    }

    pub(crate) fn apply_remote_sources(&mut self, result: Result<Vec<SourceOption>, String>) {
        match result {
            Ok(source_options) => {
                let previous_selection = self.selected_source.clone();
                self.source_options = source_options;
                self.selected_source = self
                    .source_options
                    .iter()
                    .find(|source| source.id == previous_selection)
                    .map(|source| source.id.clone())
                    .or_else(|| self.source_options.first().map(|source| source.id.clone()))
                    .unwrap_or_else(|| ALL_SOURCES.to_owned());
                self.status = FeedStatus::RemoteSourcesRefreshed;
            }
            Err(error) => {
                self.status = FeedStatus::RemoteSourcesError(error);
            }
        }
    }

    pub(crate) fn poll_remote(&mut self) -> bool {
        let message = self
            .remote_result
            .as_ref()
            .map(|receiver| receiver.try_recv());
        match message {
            Some(Ok((ticket, payload))) => {
                self.remote_result = None;
                if !self.refresh.settle(ticket) {
                    return false;
                }
                self.remote_control = None;
                self.remote_previous_status = None;
                match payload {
                    RemotePayload::Feed {
                        base_url,
                        selected_source,
                        result,
                    } => {
                        if !self.remote_feed_scope_matches(&base_url, &selected_source) {
                            self.status = FeedStatus::RemoteError(
                                "remote feed scope changed; refresh again".into(),
                            );
                        } else {
                            self.apply_remote_result_in_reading_scope(
                                result,
                                super::reading_scope::endpoint_reading_scope(&base_url),
                            );
                        }
                    }
                    RemotePayload::Sources { base_url, result } => {
                        if !self.remote_endpoint_matches(&base_url) {
                            self.status = FeedStatus::RemoteSourcesError(
                                "source discovery scope changed; discover again".into(),
                            );
                        } else {
                            self.apply_remote_sources(result);
                        }
                    }
                    RemotePayload::History {
                        base_url,
                        query,
                        result,
                    } => self.apply_history_request_result(ticket, base_url, query, result),
                    RemotePayload::HistoryEvent {
                        base_url,
                        request,
                        result,
                    } => self.apply_history_event_result(base_url, request, result),
                }
                true
            }
            Some(Err(TryRecvError::Empty)) => false,
            Some(Err(TryRecvError::Disconnected)) => {
                self.remote_result = None;
                self.remote_control = None;
                if let Some(status) = self.remote_previous_status.take() {
                    self.status = status;
                    true
                } else {
                    false
                }
            }
            None => false,
        }
    }

    pub(crate) fn selected_source_name(&self) -> &str {
        if self.selected_source == ALL_SOURCES {
            return "All sources";
        }
        self.source_options
            .iter()
            .find(|source| source.id == self.selected_source)
            .map(|source| source.name.as_str())
            .unwrap_or(self.selected_source.as_str())
    }

    fn remote_feed_scope_matches(&self, base_url: &str, selected_source: &str) -> bool {
        self.remote_endpoint_matches(base_url) && self.selected_source == selected_source
    }

    fn remote_endpoint_matches(&self, expected_base_url: &str) -> bool {
        validate_remote_base_url(&self.remote_base_url.text).as_deref() == Ok(expected_base_url)
    }

    pub(crate) fn cancel_remote_refresh(&mut self) {
        self.refresh.cancel();
        self.remote_result = None;
        self.history_cache_attempt = None;
        if let Some(mut control) = self.remote_control.take() {
            control.cancel_and_fence();
        }
    }

    #[cfg(test)]
    pub(crate) fn active_remote_transport(&self) -> Option<UreqTransport> {
        self.remote_control
            .as_ref()
            .map(RemoteTransportControl::transport)
    }
}

pub(crate) fn refresh_remote_scene(state: &mut State) {
    if let Ok(base_url) = std::env::var(REMOTE_BASE_URL_ENV) {
        state.remote_base_url = TextEdit::new(base_url);
    }
    state.begin_remote_refresh();
}

pub(crate) fn discover_remote_sources_scene(state: &mut State) {
    let _ = discover_remote_sources_with_base_url(state, std::env::var(REMOTE_BASE_URL_ENV).ok());
}

pub(crate) fn discover_remote_sources_with_base_url(
    state: &mut State,
    base_url: Option<String>,
) -> bool {
    let Some(base_url) = base_url else {
        return false;
    };
    state.remote_base_url = TextEdit::new(base_url);
    state.begin_source_discovery();
    true
}

#[cfg(test)]
mod tests {
    use siftivra_core::feed::FeedItem;
    use siftivra_core::reading::ReadingStatus;

    use super::State;
    use crate::feed::FeedStatus;
    use crate::remote_feed_result::RemoteFeedResult;
    use crate::state::reading_scope::endpoint_reading_scope;

    fn item(id: &str, title: &str) -> FeedItem {
        FeedItem::new(
            id,
            title,
            format!("https://example.test/{id}"),
            "2026-12-20T03:00:00Z",
            "hackernews",
        )
    }

    #[test]
    fn stale_complete_feed_commits_its_endpoint_reading_scope() {
        let mut state = State::default();
        assert!(state.set_reading_status("shared-article", ReadingStatus::Saved));

        state.apply_remote_result_in_reading_scope(
            Ok(RemoteFeedResult::Stale(vec![item(
                "shared-article",
                "Stale endpoint article",
            )])),
            endpoint_reading_scope("https://endpoint.example"),
        );

        assert_eq!(state.status, FeedStatus::Stale);
        assert_eq!(state.feed_items[0].title, "Stale endpoint article");
        assert_eq!(
            state.reading_status("shared-article"),
            ReadingStatus::Unread
        );
    }

    #[test]
    fn partial_or_failed_feed_keeps_the_previous_reading_scope() {
        let mut state = State::default();
        state.use_endpoint_reading_scope("https://first.example");
        state.feed_items = vec![item("shared-article", "First endpoint article")];
        assert!(state.set_reading_status("shared-article", ReadingStatus::Saved));
        let partial = RemoteFeedResult::from_parts(
            true,
            false,
            vec![],
            vec![item("partial-article", "Partial article")],
            vec![],
        );
        let expected_partial = match &partial {
            RemoteFeedResult::Degraded(degraded) => degraded.clone(),
            _ => unreachable!("partial source data is degraded"),
        };

        state.apply_remote_result_in_reading_scope(
            Ok(partial),
            endpoint_reading_scope("https://second.example"),
        );
        assert_eq!(state.status, FeedStatus::RemoteDegraded(expected_partial));
        assert_eq!(state.feed_items[0].title, "First endpoint article");
        assert_eq!(state.reading_status("shared-article"), ReadingStatus::Saved);

        state.apply_remote_result_in_reading_scope(
            Err("service unavailable".to_owned()),
            endpoint_reading_scope("https://second.example"),
        );
        assert!(matches!(state.status, FeedStatus::RemoteError(_)));
        assert_eq!(state.reading_status("shared-article"), ReadingStatus::Saved);
    }
}
