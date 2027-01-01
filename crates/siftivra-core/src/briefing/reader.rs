use super::{Error, MAX_EVENTS, MAX_UPDATES, UpdateKey};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowState {
    Active,
    Paused,
}

/// Plain state for the host's profile-scoped persistence adapter. Opening a
/// card or changing a follow never inserts an entry into `seen`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReaderState {
    pub personalization: bool,
    pub follows: BTreeMap<u64, FollowState>,
    pub seen: BTreeSet<UpdateKey>,
}

#[derive(Clone, Debug)]
pub struct Reader {
    state: ReaderState,
}

impl Default for Reader {
    fn default() -> Self {
        Self {
            state: ReaderState {
                personalization: true,
                follows: BTreeMap::new(),
                seen: BTreeSet::new(),
            },
        }
    }
}

impl Reader {
    pub fn from_state(state: ReaderState) -> Result<Self, Error> {
        if state.follows.len() > MAX_EVENTS || state.seen.len() > MAX_UPDATES {
            return Err(Error::TooMany);
        }
        if state.follows.contains_key(&0)
            || state
                .seen
                .iter()
                .any(|k| k.event == 0 || k.node == 0 || k.version == 0)
        {
            return Err(Error::Invalid);
        }
        Ok(Self { state })
    }

    pub fn state(&self) -> ReaderState {
        self.state.clone()
    }

    pub fn follow(&mut self, event: u64) -> bool {
        if event == 0
            || (!self.state.follows.contains_key(&event) && self.state.follows.len() >= MAX_EVENTS)
        {
            return false;
        }
        self.state.follows.insert(event, FollowState::Active);
        true
    }

    pub fn pause(&mut self, event: u64) -> bool {
        let Some(state) = self.state.follows.get_mut(&event) else {
            return false;
        };
        *state = FollowState::Paused;
        true
    }

    pub fn unfollow(&mut self, event: u64) -> bool {
        self.state.follows.remove(&event).is_some()
    }

    pub fn set_personalization(&mut self, enabled: bool) {
        self.state.personalization = enabled;
    }

    pub(super) fn seen(&self, key: &UpdateKey) -> bool {
        self.state.seen.contains(key)
    }

    pub fn follow_state(&self, event: u64) -> Option<FollowState> {
        self.state.follows.get(&event).copied()
    }

    pub fn enabled(&self) -> bool {
        self.state.personalization
    }

    pub(super) fn insert_seen(&mut self, key: UpdateKey) -> bool {
        if self.state.seen.contains(&key) {
            return true;
        }
        self.state.seen.len() < MAX_UPDATES && self.state.seen.insert(key)
    }
}
