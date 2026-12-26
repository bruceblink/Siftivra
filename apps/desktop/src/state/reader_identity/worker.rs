use super::*;

impl State {
    pub(super) fn set_article_decision(&mut self, key: Key, decision: ReadingDecision) -> bool {
        if !self.reading_actions_enabled() {
            return false;
        }
        if !self.reader_identity.replay.is_empty() || self.reader_identity.opening.is_some() {
            self.reader_identity.error = Some("Session changes are still being saved".into());
            return false;
        }
        let current = self
            .reader_identity
            .states
            .get(&key)
            .copied()
            .unwrap_or_default();
        if self.reader_identity.configured {
            if self.reader_identity.uncertain.is_some() {
                self.reader_identity.error =
                    Some("Use Retry to resolve the unconfirmed reading operation".into());
                return false;
            }
            if !self.reader_identity.ready
                || self.reader_identity.pending.is_some()
                || !self.reader_identity.states.contains_key(&key)
            {
                self.reader_identity.error =
                    Some("Reading state is still loading or saving".into());
                return false;
            }
            let Some(scope) = self.store_reading_scope(&key.0) else {
                self.reader_identity.error = Some("Reading source identity unavailable".into());
                return false;
            };
            let Ok(url) = CanonicalArticleUrl::parse(&key.1) else {
                return false;
            };
            let Ok(command) =
                ReadingCommand::new(Uuid::new_v4(), scope, url, current.revision, decision)
            else {
                return false;
            };
            let Some(writer) = self.reader_identity.writer.as_ref() else {
                return false;
            };
            match writer.try_apply(&command) {
                Ok(id) => {
                    self.reader_identity.pending = Some((id, key, Some(command)));
                    self.reader_identity.error = None;
                    true
                }
                Err(error) => {
                    self.reader_identity.error = Some(error.to_string());
                    false
                }
            }
        } else {
            if let Some(scope) = self.store_reading_scope(&key.0) {
                self.reader_identity.scopes.insert(key.0.clone(), scope);
            }
            let changes = self
                .reader_identity
                .session_changes
                .entry(key.clone())
                .or_default();
            if let Some(previous) = changes.iter_mut().find(|previous| {
                std::mem::discriminant(*previous) == std::mem::discriminant(&decision)
            }) {
                *previous = decision;
            } else {
                changes.push(decision);
            }
            let mut next = current;
            next.decisions.apply(decision);
            self.reader_identity.states.insert(key, next);
            true
        }
    }

    pub(crate) fn poll_reader_identity(&mut self) -> bool {
        let mut changed = self.reader_identity.poll();
        let mut seen = BTreeSet::new();
        for item in self
            .feed_items
            .iter()
            .chain(self.history_event_items.iter())
        {
            if let Some(key) = key(&self.reading_scope, item)
                && seen.insert(key.clone())
                && let Some(stored) = self.reader_identity.articles.get_mut(&key)
            {
                let updated = list_article(item.clone());
                self.reader_identity
                    .article_ids
                    .insert(key.clone(), item.id.clone());
                if *stored != updated {
                    *stored = updated;
                    changed = true;
                }
            }
        }
        if !self.reader_identity.ready
            || self.reader_identity.pending.is_some()
            || self.reader_identity.listing.is_some()
        {
            return changed;
        }
        if let Some((key, decision)) = self.reader_identity.replay.front().cloned() {
            if self.reader_identity.scope_missing
                && let Some(scope) = self.store_reading_scope(&key.0)
            {
                self.reader_identity.scopes.insert(key.0.clone(), scope);
                self.reader_identity.scope_missing = false;
                self.reader_identity.replay_blocked = false;
                self.reader_identity.error = None;
            }
            if self.reader_identity.replay_blocked {
                return changed;
            }
            let Some(scope) = self.reader_identity.scopes.get(&key.0).cloned() else {
                self.reader_identity.replay_blocked = true;
                self.reader_identity.scope_missing = true;
                self.reader_identity.error =
                    Some("Reconnect the service to save session changes".into());
                return true;
            };
            let Ok(url) = CanonicalArticleUrl::parse(&key.1) else {
                return changed;
            };
            let Some(writer) = self.reader_identity.writer.as_ref() else {
                return changed;
            };
            if !self.reader_identity.states.contains_key(&key) {
                if let Ok(id) = writer.try_load(scope, url) {
                    self.reader_identity.pending = Some((id, key, None));
                }
            } else {
                let revision = self.reader_identity.states[&key].revision;
                if let Ok(command) =
                    ReadingCommand::new(Uuid::new_v4(), scope, url, revision, decision)
                    && let Ok(id) = writer.try_apply(&command)
                {
                    self.reader_identity.pending = Some((id, key, Some(command)));
                }
            }
            return changed;
        }
        if let Some(kind) = match self.workspace {
            crate::state::Workspace::ReadingList => Some(ReadingListKind::Saved),
            crate::state::Workspace::Hidden => Some(ReadingListKind::Hidden),
            _ => None,
        } {
            let list_key = (self.reading_scope.clone(), kind == ReadingListKind::Hidden);
            let cursor = self.reader_identity.lists.get(&list_key);
            if cursor.is_none() || self.reader_identity.list_more.as_ref() == Some(&list_key) {
                if !self.reader_identity.list_failed.contains(&list_key)
                    && let Some(scope) = self.store_reading_scope(&self.reading_scope)
                    && let Some(writer) = self.reader_identity.writer.as_ref()
                    && let Ok(id) = writer.try_list(scope, kind, cursor.cloned().flatten(), 100)
                {
                    self.reader_identity.listing = Some((id, self.reading_scope.clone(), kind));
                    self.reader_identity.list_more = None;
                }
                return changed;
            }
        }
        let scope = &self.reading_scope;
        let next = self
            .feed_items
            .iter()
            .chain(self.history_event_items.iter())
            .chain(self.reader_identity.articles.values())
            .filter_map(|item| key(scope, item))
            .find(|key| {
                !self.reader_identity.states.contains_key(key)
                    && !self.reader_identity.failed.contains(key)
            });
        if let Some(key) = next {
            let Some(scope) = self.store_reading_scope(&key.0) else {
                self.reader_identity.failed.insert(key);
                return true;
            };
            let Ok(url) = CanonicalArticleUrl::parse(&key.1) else {
                return changed;
            };
            if let Some(writer) = self.reader_identity.writer.as_ref()
                && let Ok(id) = writer.try_load(scope, url)
            {
                self.reader_identity.pending = Some((id, key, None));
            }
        }
        changed
    }
}
