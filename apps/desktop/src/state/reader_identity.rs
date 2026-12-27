//! URL-scoped reading state for the desktop. Legacy ID records remain separate.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use siftivra_core::feed::FeedItem;
use siftivra_core::reading::{ReadingScope as LegacyScope, ReadingStatus};
use siftivra_core::vnext::{CanonicalArticleUrl, ReaderDecisions, ReadingDecision};
use siftivra_user_store::{
    ReadingCommand, ReadingListCursor, ReadingListKind, ReadingOutcome, ReadingProfile,
    ReadingScope, ReadingState, ReadingTaskId, ReadingWriter, ReadingWriterEvent,
    ReadingWriterResult,
};
use uuid::Uuid;

use super::State;

mod controls;
mod later;
#[cfg(test)]
mod list_tests;
mod worker;

type Key = (LegacyScope, String);
type ListKey = (LegacyScope, ReadingListKind);

#[cfg(not(test))]
fn default_profile_path() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    let base = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join("Library/Application Support/Siftivra"));
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("Siftivra"));
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .map(|base| base.join("siftivra"));
    base.map(|base| base.join("reading-profile-v2"))
}

#[derive(Default)]
pub(crate) struct ReaderIdentity {
    states: BTreeMap<Key, ReadingState>,
    articles: BTreeMap<Key, FeedItem>,
    article_ids: BTreeMap<Key, String>,
    lists: BTreeMap<ListKey, Option<ReadingListCursor>>,
    list_failed: BTreeSet<ListKey>,
    list_more: BTreeSet<ListKey>,
    listing: Option<(ReadingTaskId, LegacyScope, ReadingListKind)>,
    opening: Option<ReadingTaskId>,
    session_changes: BTreeMap<Key, Vec<ReadingDecision>>,
    scopes: BTreeMap<LegacyScope, ReadingScope>,
    replay: VecDeque<(Key, ReadingDecision)>,
    replay_blocked: bool,
    scope_missing: bool,
    startup_failed: bool,
    failed: BTreeSet<Key>,
    writer: Option<ReadingWriter>,
    configured: bool,
    ready: bool,
    pending: Option<(ReadingTaskId, Key, Option<ReadingCommand>)>,
    uncertain: Option<(Key, ReadingCommand)>,
    selected_event: Option<(LegacyScope, String, String)>,
    pub(crate) error: Option<String>,
}

fn key(scope: &LegacyScope, item: &FeedItem) -> Option<Key> {
    let url = CanonicalArticleUrl::parse(&item.url).ok()?;
    Some((scope.clone(), url.as_str().to_owned()))
}

fn list_article(mut item: FeedItem) -> FeedItem {
    if let Ok(url) = CanonicalArticleUrl::parse(&item.url) {
        item.id = url
            .identity()
            .digest()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
    }
    item
}

impl ReaderIdentity {
    #[cfg(test)]
    pub(crate) fn pending_command_for_test(&self) -> Option<ReadingCommand> {
        self.pending
            .as_ref()
            .and_then(|(_, _, command)| command.clone())
    }

    pub(crate) fn configured(&self) -> bool {
        self.configured
    }

    pub(crate) fn unconfirmed_write(&self) -> bool {
        !self.replay.is_empty()
            || self.opening.is_some()
            || self.uncertain.is_some()
            || self
                .pending
                .as_ref()
                .is_some_and(|(_, _, command)| command.is_some())
    }

    pub(crate) fn uncertain_write(&self) -> bool {
        self.uncertain.is_some() || self.replay_blocked
    }

    pub(crate) fn has_writer(&self) -> bool {
        self.writer.is_some()
    }

    pub(crate) fn start(&mut self, wake: Arc<dyn Fn() + Send + Sync>) {
        if self.writer.is_some() {
            return;
        }
        let profile = if let Some(path) =
            std::env::var_os("SIFTIVRA_READING_PROFILE_DIR").filter(|p| !p.is_empty())
        {
            if std::env::var_os("SIFTIVRA_READING_PROFILE_CREATE").as_deref()
                == Some(std::ffi::OsStr::new("1"))
            {
                ReadingProfile::Create(PathBuf::from(path))
            } else {
                ReadingProfile::OpenIfExists(PathBuf::from(path))
            }
        } else {
            #[cfg(test)]
            return;
            #[cfg(not(test))]
            {
                let Some(path) = default_profile_path() else {
                    return;
                };
                ReadingProfile::OpenIfExists(path)
            }
        };
        self.configured = true;
        match ReadingWriter::spawn(profile, move || wake()) {
            Ok(writer) => self.writer = Some(writer),
            Err(error) => self.error = Some(error.to_string()),
        }
    }

    fn decisions(&self, key: &Key) -> ReaderDecisions {
        self.states
            .get(key)
            .map(|state| state.decisions)
            .unwrap_or_default()
    }

    pub(crate) fn stop(&mut self) {
        if let Some(writer) = self.writer.take() {
            writer.close();
            drop(writer);
        }
        if self.pending.is_some() {
            self.error = Some("Reading operation awaiting recovery".into());
        }
    }

    fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(event) = self.writer.as_ref().and_then(ReadingWriter::try_event) {
            changed = true;
            match event {
                ReadingWriterEvent::Ready => self.ready = true,
                ReadingWriterEvent::ProfileMissing => {
                    self.configured = false;
                    self.ready = false;
                }
                ReadingWriterEvent::StartupFailed(error) => {
                    self.ready = false;
                    self.startup_failed = true;
                    self.error = Some(error.to_string());
                }
                ReadingWriterEvent::Panicked { .. } => {
                    self.ready = false;
                    self.error = Some("Reading worker stopped".into());
                }
                ReadingWriterEvent::Finished {
                    task_id,
                    result: ReadingWriterResult::ProfileOpened(result),
                } => {
                    if self.opening.take() != Some(task_id) {
                        self.error = Some("Unexpected reading profile task".into());
                        continue;
                    }
                    match result {
                        Ok(()) => {
                            self.ready = true;
                            self.configured = true;
                            self.startup_failed = false;
                            self.error = None;
                            for (key, decisions) in std::mem::take(&mut self.session_changes) {
                                for decision in decisions {
                                    self.replay.push_back((key.clone(), decision));
                                }
                                self.states.remove(&key);
                            }
                        }
                        Err(error) => {
                            if error == siftivra_user_store::ReadingStoreError::NotFound {
                                self.startup_failed = false;
                            }
                            self.configured = self.startup_failed;
                            self.error = Some(error.to_string());
                        }
                    }
                }
                ReadingWriterEvent::Finished {
                    task_id,
                    result: ReadingWriterResult::Listed(result),
                } => {
                    let Some((id, scope, kind)) = self.listing.as_ref() else {
                        self.error = Some("Unexpected reading list result".into());
                        continue;
                    };
                    if *id != task_id {
                        self.error = Some("Unexpected reading list task".into());
                        continue;
                    }
                    let (scope, kind) = (scope.clone(), *kind);
                    self.listing = None;
                    let list_key = (scope.clone(), kind);
                    match result {
                        Ok(page) => {
                            for entry in page.entries {
                                let url = entry.article.as_str().to_owned();
                                let key = (scope.clone(), url.clone());
                                self.states.insert(key.clone(), entry.state);
                                self.articles.entry(key).or_insert_with(|| {
                                    list_article(FeedItem::new(
                                        url.clone(),
                                        url.clone(),
                                        url,
                                        "",
                                        "Reading",
                                    ))
                                });
                            }
                            self.lists.insert(list_key, page.next);
                        }
                        Err(error) => {
                            // Preserve a failed continuation for an explicit retry.
                            if self.lists.get(&list_key).is_some_and(Option::is_some) {
                                self.list_more.insert(list_key.clone());
                            }
                            self.list_failed.insert(list_key);
                            self.error = Some(format!("Reading list needs attention · {error}"));
                        }
                    }
                }
                ReadingWriterEvent::Finished { task_id, result } => {
                    let Some((id, key, command)) = self.pending.take() else {
                        self.error = Some("Unexpected reading result".into());
                        continue;
                    };
                    if id != task_id {
                        self.error = Some("Unexpected reading task".into());
                        continue;
                    }
                    match result {
                        ReadingWriterResult::Loaded(Ok(state)) => {
                            self.states.insert(key, state);
                        }
                        ReadingWriterResult::Applied(Ok(
                            ReadingOutcome::Committed(receipt) | ReadingOutcome::Replayed(receipt),
                        )) => {
                            if command.is_some() {
                                // Refresh the committed state from SQLite before showing it.
                                let _ = receipt;
                                self.states.remove(&key);
                                self.failed.remove(&key);
                                self.lists.retain(|(scope, _), _| scope != &key.0);
                                self.list_more.retain(|(scope, _)| scope != &key.0);
                                self.list_failed.retain(|(scope, _)| scope != &key.0);
                                self.uncertain = None;
                                self.replay_blocked = false;
                                self.error = None;
                                if self
                                    .replay
                                    .front()
                                    .is_some_and(|(replay_key, _)| replay_key == &key)
                                {
                                    self.replay.pop_front();
                                }
                            }
                        }
                        ReadingWriterResult::Loaded(Err(error))
                        | ReadingWriterResult::Applied(Err(error))
                        | ReadingWriterResult::Receipt(Err(error)) => {
                            if error == siftivra_user_store::ReadingStoreError::CommitUnknown
                                && let Some(command) = command.as_ref()
                            {
                                self.uncertain = Some((key.clone(), command.clone()));
                            }
                            self.failed.insert(key);
                            if !self.replay.is_empty() {
                                self.replay_blocked = true;
                            }
                            self.error = Some(format!("Reading state needs attention · {error}"));
                        }
                        ReadingWriterResult::Receipt(Ok(_)) => {}
                        ReadingWriterResult::Listed(_) => unreachable!(),
                        ReadingWriterResult::ProfileOpened(_) => unreachable!(),
                    }
                }
            }
        }
        changed
    }
}

impl State {
    fn reader_list_key(&self) -> Option<ListKey> {
        let kind = match self.workspace {
            super::Workspace::ReadingList => ReadingListKind::Saved,
            super::Workspace::Later => ReadingListKind::Later,
            super::Workspace::Hidden => ReadingListKind::Hidden,
            _ => return None,
        };
        Some((self.reading_scope.clone(), kind))
    }

    fn remember_reading_article(&mut self, key: Key, item: &FeedItem, service_id: bool) {
        if service_id {
            self.reader_identity
                .article_ids
                .insert(key.clone(), item.id.clone());
        }
        self.reader_identity
            .articles
            .insert(key, list_article(item.clone()));
    }

    pub(crate) fn article_display_id<'a>(&'a self, item: &'a FeedItem) -> Option<&'a str> {
        if matches!(
            self.workspace,
            super::Workspace::ReadingList | super::Workspace::Later | super::Workspace::Hidden
        ) {
            let key = key(&self.reading_scope, item)?;
            self.reader_identity
                .article_ids
                .get(&key)
                .map(String::as_str)
        } else {
            Some(&item.id)
        }
    }

    pub(crate) fn reader_storage_label(&self) -> &'static str {
        if self.reader_identity.unconfirmed_write() || self.reader_identity.opening.is_some() {
            "Reading changes pending"
        } else if self.reader_identity.ready {
            "Local reading"
        } else if self.reader_identity.configured {
            "Reading storage starting"
        } else {
            "Reading in this session"
        }
    }

    pub(crate) fn reader_list_items(&self) -> Vec<&FeedItem> {
        self.reader_identity
            .articles
            .iter()
            .filter_map(|(key, item)| (key.0 == self.reading_scope).then_some(item))
            .collect()
    }

    pub(crate) fn article_saved_count(&self) -> usize {
        self.reader_identity
            .states
            .iter()
            .filter(|((scope, _), state)| {
                scope == &self.reading_scope && state.decisions.saved_at_ms.is_some()
            })
            .count()
    }

    fn store_reading_scope(&self, scope: &LegacyScope) -> Option<ReadingScope> {
        let node = self
            .remote_feed_node
            .as_ref()
            .into_iter()
            .chain(self.history_results_node.as_ref())
            .chain(self.remote_source_directory_node.as_ref())
            .find(|node| node.scope_key() == scope.node_scope());
        let (endpoint, node_id, namespace) = if let Some(node) = node {
            (node.endpoint(), node.node_id(), "latestnews")
        } else if scope.node_scope() == "desktop" {
            (
                "https://offline.siftivra.invalid",
                "local-fixtures",
                "fixtures",
            )
        } else {
            return None;
        };
        ReadingScope::new(
            endpoint,
            node_id,
            scope.account_scope(),
            scope.profile(),
            namespace,
        )
        .ok()
    }

    pub(crate) fn select_event_article(&mut self, id: String, scope: &LegacyScope) {
        if &self.reading_scope == scope
            && let Some(origin) = self.selected_item.clone()
        {
            self.reader_identity.selected_event = Some((scope.clone(), origin, id));
        }
    }

    pub(crate) fn clear_event_article_selection(&mut self) {
        self.reader_identity.selected_event = None;
    }

    pub(crate) fn selected_event_article(&self) -> Option<&FeedItem> {
        let (scope, origin, id) = self.reader_identity.selected_event.as_ref()?;
        if self.workspace != super::Workspace::History
            || scope != &self.reading_scope
            || self.selected_item.as_ref() != Some(origin)
        {
            return None;
        }
        self.history_event_items.iter().find(|item| &item.id == id)
    }

    pub(crate) fn reader_has_unconfirmed_write(&self) -> bool {
        self.reader_identity.unconfirmed_write()
    }

    pub(crate) fn reader_has_uncertain_write(&self) -> bool {
        self.reader_identity.uncertain_write()
    }

    pub(crate) fn stop_reader_identity(&mut self) -> bool {
        let had_writer = self.reader_identity.has_writer();
        self.reader_identity.stop();
        had_writer
    }

    pub(crate) fn article_reading_status(&self, item: &FeedItem) -> ReadingStatus {
        let Some(key) = key(&self.reading_scope, item) else {
            return ReadingStatus::Unread;
        };
        let decisions = self.reader_identity.decisions(&key);
        if decisions.hidden_at_ms.is_some() {
            ReadingStatus::Hidden
        } else if decisions.saved_at_ms.is_some() {
            ReadingStatus::Saved
        } else if decisions.read_at_ms.is_some() {
            ReadingStatus::Read
        } else {
            ReadingStatus::Unread
        }
    }

    pub(crate) fn article_action_active(&self, item: &FeedItem, action: ReadingStatus) -> bool {
        let Some(key) = key(&self.reading_scope, item) else {
            return false;
        };
        let decisions = self.reader_identity.decisions(&key);
        match action {
            ReadingStatus::Read => decisions.read_at_ms.is_some(),
            ReadingStatus::Saved => decisions.saved_at_ms.is_some(),
            ReadingStatus::Hidden => decisions.hidden_at_ms.is_some(),
            ReadingStatus::Unread => false,
        }
    }

    pub(crate) fn set_article_reading_status(
        &mut self,
        item: &FeedItem,
        status: ReadingStatus,
    ) -> bool {
        let Some(key) = key(&self.reading_scope, item) else {
            return false;
        };
        self.remember_reading_article(
            key.clone(),
            item,
            !matches!(
                self.workspace,
                super::Workspace::ReadingList | super::Workspace::Later | super::Workspace::Hidden
            ),
        );
        if !self.reading_actions_enabled() {
            return false;
        }
        let current = self
            .reader_identity
            .states
            .get(&key)
            .copied()
            .unwrap_or_default();
        let now = u64::try_from(super::current_time_ms()).ok();
        let decision = match status {
            ReadingStatus::Read => ReadingDecision::Read(now),
            ReadingStatus::Saved => ReadingDecision::Saved(now),
            ReadingStatus::Hidden => ReadingDecision::Hidden(now),
            ReadingStatus::Unread => {
                if current.decisions.hidden_at_ms.is_some() {
                    ReadingDecision::Hidden(None)
                } else if current.decisions.saved_at_ms.is_some() {
                    ReadingDecision::Saved(None)
                } else {
                    ReadingDecision::Read(None)
                }
            }
        };
        self.set_article_decision(key, decision)
    }

    pub(crate) fn toggle_article_reading(
        &mut self,
        item: &FeedItem,
        action: ReadingStatus,
    ) -> bool {
        let Some(key) = key(&self.reading_scope, item) else {
            return false;
        };
        self.remember_reading_article(
            key.clone(),
            item,
            !matches!(
                self.workspace,
                super::Workspace::ReadingList | super::Workspace::Later | super::Workspace::Hidden
            ),
        );
        if self.article_action_active(item, action) {
            // Clear only the requested field even when other flags are set.
            self.set_article_decision(
                key,
                match action {
                    ReadingStatus::Read => ReadingDecision::Read(None),
                    ReadingStatus::Saved => ReadingDecision::Saved(None),
                    ReadingStatus::Hidden => ReadingDecision::Hidden(None),
                    ReadingStatus::Unread => return false,
                },
            )
        } else {
            self.set_article_reading_status(item, action)
        }
    }

    pub(crate) fn toggle_article_reading_in_scope(
        &mut self,
        item: &FeedItem,
        scope: &LegacyScope,
        action: ReadingStatus,
    ) -> bool {
        if &self.reading_scope != scope {
            return false;
        }
        self.toggle_article_reading(item, action)
    }
}

pub(crate) fn reap_reader_identity(deadline: Instant) {
    if let Some(report) = siftivra_user_store::reap_deferred_reading_writer(deadline) {
        eprintln!(
            "reading writer cleanup task={} result={:?}",
            report.task_id.get(),
            report.outcome
        );
    }
}
