//! Explicit, local topic rules over reviewed event metadata only.
use super::{Event, Lane, Snapshot, current_updates, latest};

pub const MAX_TOPIC_RULES: usize = 64;
const MAX_TERMS: usize = 16;
const MAX_TERM_BYTES: usize = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TopicRule {
    pub id: u64,
    pub name: String,
    pub topic: String,
    pub aliases: Vec<String>,
    pub exclusions: Vec<String>,
    pub paused: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RulePreview {
    pub rule: TopicRule,
    /// Total matches at the cutoff, including those beyond the example limit.
    pub total: usize,
    pub examples: Vec<(u64, String)>,
}

impl TopicRule {
    pub fn valid(&self) -> bool {
        let valid_term = |s: &str| {
            !s.trim().is_empty() && s.len() <= MAX_TERM_BYTES && !s.chars().any(char::is_control)
        };
        self.id != 0
            && valid_term(&self.name)
            && valid_term(&self.topic)
            && self.aliases.len() <= MAX_TERMS
            && self.exclusions.len() <= MAX_TERMS
            && self
                .aliases
                .iter()
                .chain(&self.exclusions)
                .all(|s| valid_term(s))
    }

    fn matches(&self, event: &Event) -> bool {
        !self.paused && self.matches_metadata(event)
    }

    fn matches_metadata(&self, event: &Event) -> bool {
        if event.lane == Lane::Report {
            return false;
        }
        let title = event.title.to_lowercase();
        let topic = event.topic.to_lowercase();
        let matches = |term: &str| {
            let term = term.trim().to_lowercase();
            !term.is_empty() && (topic.contains(&term) || title.contains(&term))
        };
        (matches(&self.topic) || self.aliases.iter().any(|s| matches(s)))
            && !self.exclusions.iter().any(|s| matches(s))
    }
}

impl Snapshot {
    pub fn event_follow_state(
        &self,
        event: u64,
        reader: &super::Reader,
    ) -> Option<super::FollowState> {
        self.events
            .get(&event)
            .and_then(|event| self.effective_follow(event, reader))
    }

    /// Preserve an explicit unfollow even if a topic rule would match again.
    pub fn unfollow_event(&self, event: u64, reader: &mut super::Reader) -> bool {
        let Some(event) = self.events.get(&event) else {
            return false;
        };
        if self.effective_follow(event, reader).is_none() {
            return false;
        }
        if reader
            .rules()
            .values()
            .any(|rule| rule.matches_metadata(event))
        {
            reader.dismiss_rule_match(event.id)
        } else {
            reader.unfollow(event.id)
        }
    }

    /// Preview never changes reader state. Examples have a stable ID order.
    pub fn preview_rule(&self, rule: &TopicRule, as_of_ms: u64) -> Option<RulePreview> {
        if !rule.valid() {
            return None;
        }
        let matches: Vec<_> = self
            .events
            .values()
            .filter(|event| {
                rule.matches(event) && latest(&current_updates(event, as_of_ms)).is_some()
            })
            .collect();
        Some(RulePreview {
            rule: rule.clone(),
            total: matches.len(),
            examples: matches
                .iter()
                .take(8)
                .map(|e| (e.id, e.title.clone()))
                .collect(),
        })
    }

    pub(super) fn effective_follow(
        &self,
        event: &Event,
        reader: &super::Reader,
    ) -> Option<super::FollowState> {
        if reader.dismissed(event.id) {
            return None;
        }
        reader.follow_state(event.id).or_else(|| {
            reader
                .rules()
                .values()
                .any(|rule| rule.matches(event))
                .then_some(super::FollowState::Active)
        })
    }
}
