use super::{Error, MAX_EVENTS, MAX_TOPIC_RULES, MAX_UPDATES, TopicRule, UpdateKey};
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
    pub rules: BTreeMap<u64, TopicRule>,
    /// Explicitly unfollowed rule matches remain excluded until followed again.
    pub dismissed: BTreeSet<u64>,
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
                rules: BTreeMap::new(),
                dismissed: BTreeSet::new(),
            },
        }
    }
}

impl Reader {
    pub fn from_state(state: ReaderState) -> Result<Self, Error> {
        if state.follows.len() > MAX_EVENTS
            || state.seen.len() > MAX_UPDATES
            || state.rules.len() > MAX_TOPIC_RULES
            || state.dismissed.len() > MAX_EVENTS
        {
            return Err(Error::TooMany);
        }
        if state.follows.contains_key(&0)
            || state.dismissed.contains(&0)
            || state
                .dismissed
                .iter()
                .any(|id| state.follows.contains_key(id))
            || state
                .rules
                .iter()
                .any(|(id, rule)| *id != rule.id || !rule.valid())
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
        self.state.dismissed.remove(&event);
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

    pub fn rules(&self) -> &BTreeMap<u64, TopicRule> {
        &self.state.rules
    }

    pub fn has_topic_preferences(&self) -> bool {
        !self.state.rules.is_empty() || !self.state.dismissed.is_empty()
    }

    pub fn save_rule(&mut self, rule: TopicRule) -> bool {
        if !rule.valid()
            || (!self.state.rules.contains_key(&rule.id)
                && self.state.rules.len() >= MAX_TOPIC_RULES)
        {
            return false;
        }
        self.state.rules.insert(rule.id, rule);
        true
    }

    pub fn remove_rule(&mut self, id: u64) -> bool {
        self.state.rules.remove(&id).is_some()
    }

    pub fn reset_rules(&mut self) -> bool {
        let changed = !self.state.rules.is_empty() || !self.state.dismissed.is_empty();
        self.state.rules.clear();
        self.state.dismissed.clear();
        changed
    }

    pub fn pause_rule(&mut self, id: u64, paused: bool) -> bool {
        let Some(rule) = self.state.rules.get_mut(&id) else {
            return false;
        };
        rule.paused = paused;
        true
    }

    pub(super) fn dismissed(&self, event: u64) -> bool {
        self.state.dismissed.contains(&event)
    }

    pub fn dismiss_rule_match(&mut self, event: u64) -> bool {
        if event == 0
            || (!self.state.dismissed.contains(&event) && self.state.dismissed.len() >= MAX_EVENTS)
        {
            return false;
        }
        self.state.follows.remove(&event);
        self.state.dismissed.insert(event)
    }

    pub(super) fn insert_seen(&mut self, key: UpdateKey) -> bool {
        if self.state.seen.contains(&key) {
            return true;
        }
        self.state.seen.len() < MAX_UPDATES && self.state.seen.insert(key)
    }
}
