use super::*;

impl State {
    pub(crate) fn retry_reader_identity(&mut self) -> bool {
        if !self.reading_actions_enabled() || self.reader_identity.pending.is_some() {
            return false;
        }
        if self.reader_identity.startup_failed {
            let Some(writer) = self.reader_identity.writer.as_ref() else {
                return false;
            };
            return match writer.try_retry_profile() {
                Ok(id) => {
                    self.reader_identity.opening = Some(id);
                    true
                }
                Err(error) => {
                    self.reader_identity.error = Some(error.to_string());
                    false
                }
            };
        }
        if self.reader_identity.uncertain.is_none() {
            self.reader_identity.replay_blocked = false;
            self.reader_identity.list_failed.clear();
            self.reader_identity.failed.clear();
            self.reader_identity.error = None;
            return true;
        }
        let Some((key, command)) = self.reader_identity.uncertain.as_ref() else {
            return false;
        };
        let Some(writer) = self.reader_identity.writer.as_ref() else {
            return false;
        };
        match writer.try_apply(command) {
            Ok(id) => {
                self.reader_identity.pending = Some((id, key.clone(), Some(command.clone())));
                true
            }
            Err(error) => {
                self.reader_identity.error = Some(error.to_string());
                false
            }
        }
    }

    pub(crate) fn reader_retry_available(&self) -> bool {
        (self.reader_identity.startup_failed
            || self.reader_identity.uncertain.is_some()
            || self.reader_identity.replay_blocked
            || self
                .reader_identity
                .failed
                .iter()
                .any(|key| !self.reader_identity.states.contains_key(key))
            || !self.reader_identity.list_failed.is_empty())
            && self.reader_identity.pending.is_none()
            && self.reader_identity.opening.is_none()
    }

    pub(crate) fn reader_enable_available(&self) -> bool {
        !self.reader_identity.configured && self.reader_identity.writer.is_some()
    }

    pub(crate) fn reader_list_next_available(&self) -> bool {
        let hidden = match self.workspace {
            crate::state::Workspace::ReadingList => false,
            crate::state::Workspace::Hidden => true,
            _ => return false,
        };
        self.reader_identity.listing.is_none()
            && self
                .reader_identity
                .lists
                .get(&(self.reading_scope.clone(), hidden))
                .is_some_and(Option::is_some)
    }

    pub(crate) fn reader_list_next(&mut self) -> bool {
        if !self.reader_list_next_available() {
            return false;
        }
        self.reader_identity.list_more = Some((
            self.reading_scope.clone(),
            self.workspace == crate::state::Workspace::Hidden,
        ));
        true
    }

    pub(crate) fn enable_reader_identity(&mut self) -> bool {
        let Some(writer) = self.reader_identity.writer.as_ref() else {
            return false;
        };
        match writer.try_create_profile() {
            Ok(id) => {
                self.reader_identity.opening = Some(id);
                self.reader_identity.configured = true;
                true
            }
            Err(error) => {
                self.reader_identity.error = Some(error.to_string());
                false
            }
        }
    }
}
