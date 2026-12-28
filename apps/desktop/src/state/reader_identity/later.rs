use super::*;

impl State {
    /// A read-later decision is independent of the legacy reading status.
    pub(crate) fn article_later_at(&self, item: &FeedItem) -> Option<u64> {
        let key = key(&self.reading_scope, item)?;
        self.reader_identity.decisions(&key).later_at_ms
    }

    pub(crate) fn toggle_article_later_in_scope(
        &mut self,
        item: &FeedItem,
        scope: &LegacyScope,
    ) -> bool {
        if &self.reading_scope != scope || !self.reading_actions_enabled() {
            return false;
        }
        let Some(key) = key(scope, item) else {
            return false;
        };
        let time = if self.reader_identity.decisions(&key).later_at_ms.is_some() {
            None
        } else {
            let Ok(now) = u64::try_from(crate::state::current_time_ms()) else {
                return false;
            };
            Some(now)
        };
        let service_id = self.reader_list_key().is_none();
        self.remember_reading_article(key.clone(), item, service_id);
        self.set_article_decision(key, ReadingDecision::Later(time))
    }
}
