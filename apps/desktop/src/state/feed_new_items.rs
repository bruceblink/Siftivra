use std::collections::BTreeSet;

use siftivra_api::RemoteNodeIdentity;

use super::{
    FeedColumnFilter, FeedTimeRange, FeedTypeFilter, State, Workspace, filtered_items_for_state,
};

// Stop tracking a scope at the limit instead of evicting URLs and counting
// previously seen articles again after a truncated response.
const MAX_SEEN_URLS: usize = 10_000;

#[derive(Clone, Eq, PartialEq)]
struct Scope {
    node: RemoteNodeIdentity,
    source: String,
    time: FeedTimeRange,
    column: FeedColumnFilter,
    source_type: FeedTypeFilter,
    search: String,
}

#[derive(Default)]
pub(crate) struct FeedNewItems {
    scope: Option<Scope>,
    seen: BTreeSet<String>,
    pending: BTreeSet<String>,
    had_items: bool,
    limit_reached: bool,
}

impl State {
    fn feed_notice_scope(&self) -> Option<Scope> {
        if self.workspace != Workspace::Feed || self.retained_feed_source_fallback {
            return None;
        }
        Some(Scope {
            node: self.remote_feed_node.clone()?,
            source: self.selected_source.clone(),
            time: self.displayed_feed_time_range?,
            column: self.feed_column_filter.clone(),
            source_type: self.feed_type_filter,
            search: self.filter_text.text.trim().to_lowercase(),
        })
    }

    pub(crate) fn clear_feed_new_items(&mut self) {
        self.feed_new_items = FeedNewItems::default();
    }

    /// Record only a complete, accepted response after the displayed scope is set.
    /// URLs are session-only and never used as reading-state keys.
    pub(super) fn record_feed_new_items(&mut self) {
        let Some(scope) = self.feed_notice_scope() else {
            self.clear_feed_new_items();
            return;
        };
        if self.feed_new_items.scope.as_ref() != Some(&scope) {
            self.clear_feed_new_items();
            self.feed_new_items.scope = Some(scope);
        }
        let visible = filtered_items_for_state(self)
            .into_iter()
            .map(|item| item.url.clone())
            .collect::<BTreeSet<_>>();
        let all = self
            .feed_items
            .iter()
            .map(|item| item.url.clone())
            .collect::<BTreeSet<_>>();
        let notice = &mut self.feed_new_items;
        notice.pending.retain(|url| visible.contains(url));
        if notice.had_items && !notice.limit_reached {
            notice
                .pending
                .extend(visible.difference(&notice.seen).cloned());
        }
        notice.had_items = !all.is_empty();
        if !notice.limit_reached {
            notice.seen.extend(all);
            if notice.seen.len() > MAX_SEEN_URLS {
                notice.limit_reached = true;
                notice.seen.clear();
            }
        }
    }

    pub(crate) fn feed_new_items_count(&self) -> usize {
        if self.feed_new_items.scope.is_some()
            && self.feed_new_items.scope == self.feed_notice_scope()
        {
            // Reading actions can hide a pending article between refreshes.
            filtered_items_for_state(self)
                .into_iter()
                .map(|item| &item.url)
                .filter(|url| self.feed_new_items.pending.contains(*url))
                .collect::<BTreeSet<_>>()
                .len()
        } else {
            0
        }
    }

    pub(crate) fn feed_new_items_limited(&self) -> bool {
        self.feed_new_items.limit_reached
            && self.feed_new_items.scope.is_some()
            && self.feed_new_items.scope == self.feed_notice_scope()
    }

    pub(crate) fn acknowledge_feed_new_items(&mut self) {
        self.feed_new_items.pending.clear();
    }
}
