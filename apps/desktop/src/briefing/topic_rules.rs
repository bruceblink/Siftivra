//! Staged topic rules are local to the current briefing and require confirmation.
use super::*;
use rune::TextEdit;
use siftivra_core::briefing::{MAX_TOPIC_RULES, RulePreview, TopicRule};

pub(crate) struct TopicDraft {
    pub(crate) name: TextEdit,
    pub(crate) topic: TextEdit,
    pub(crate) aliases: TextEdit,
    pub(crate) exclusions: TextEdit,
    preview: Option<RulePreview>,
}

impl Default for TopicDraft {
    fn default() -> Self {
        Self {
            name: TextEdit::new(""),
            topic: TextEdit::new(""),
            aliases: TextEdit::new(""),
            exclusions: TextEdit::new(""),
            preview: None,
        }
    }
}

impl TopicDraft {
    pub(crate) fn clear_preview(&mut self) {
        self.preview = None;
    }

    fn rule(&self, id: u64) -> TopicRule {
        let terms = |text: &str| {
            text.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        };
        TopicRule {
            id,
            name: self.name.text.trim().into(),
            topic: self.topic.text.trim().into(),
            aliases: terms(&self.aliases.text),
            exclusions: terms(&self.exclusions.text),
            paused: false,
        }
    }
}

impl BriefingState {
    pub(crate) fn has_topic_preferences(&self) -> bool {
        self.reader.has_topic_preferences()
    }

    pub(crate) fn can_edit_topics(&self) -> bool {
        !self.import_pending && self.profile_ready && self.reader.enabled()
    }

    fn next_topic_id(&self) -> Option<u64> {
        (1..=MAX_TOPIC_RULES as u64).find(|id| !self.reader.rules().contains_key(id))
    }

    pub(crate) fn topic_preview(&self) -> Option<RulePreview> {
        let preview = self.topic_draft.preview.as_ref()?;
        (self.topic_draft.rule(preview.rule.id) == preview.rule).then(|| preview.clone())
    }

    pub(crate) fn topic_rules(&self) -> Vec<TopicRule> {
        self.reader.rules().values().cloned().collect()
    }

    pub(crate) fn preview_topic(&mut self) {
        self.topic_draft.clear_preview();
        let Some(id) = self.next_topic_id() else {
            self.error = Some("Topic rule limit reached.".into());
            return;
        };
        let rule = self.topic_draft.rule(id);
        self.topic_draft.preview = self.loaded.snapshot.preview_rule(&rule, self.as_of_ms());
        if self.topic_draft.preview.is_none() {
            self.error = Some("Enter a name and topic. Each term must be at most 128 bytes and each list at most 16 terms.".into());
        }
    }

    pub(crate) fn save_topic(&mut self) {
        if !self.can_change_reader() || !self.reader.enabled() {
            return;
        }
        let Some(preview) = self.topic_preview() else {
            return;
        };
        if self.reader.save_rule(preview.rule) {
            self.topic_draft = TopicDraft::default();
            self.save_reader();
            self.select_first();
        }
    }

    pub(crate) fn pause_topic(&mut self, id: u64, paused: bool) {
        if self.can_change_reader() && self.reader.pause_rule(id, paused) {
            self.save_reader();
            self.select_first();
        }
    }

    pub(crate) fn remove_topic(&mut self, id: u64) {
        if self.can_change_reader() && self.reader.remove_rule(id) {
            self.save_reader();
            self.select_first();
        }
    }

    pub(crate) fn reset_topics(&mut self) {
        if self.can_change_reader() && self.reader.reset_rules() {
            self.topic_draft.clear_preview();
            self.save_reader();
            self.select_first();
        }
    }

    pub(crate) fn pause(&mut self, id: u64) {
        if self.can_change_reader()
            && self.follow_state(id) == Some(FollowState::Active)
            && (self.reader.pause(id) || (self.reader.follow(id) && self.reader.pause(id)))
        {
            self.save_reader();
        }
    }

    pub(crate) fn unfollow(&mut self, id: u64) {
        if self.can_change_reader() && self.loaded.snapshot.unfollow_event(id, &mut self.reader) {
            self.save_reader();
            if self.mode == BriefingMode::Following {
                self.compact_detail = false;
                self.return_focus = None;
                self.select_first();
            }
        }
    }
}
