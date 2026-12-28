use siftivra_core::feed::FeedItem;
use siftivra_core::reading::ReadingStatus;

use crate::feed::ALL_SOURCES;

use super::{FeedColumnFilter, FeedColumnIndex, FeedTypeFilter, FeedTypeIndex, State, Workspace};

pub(crate) fn filtered_items<'a>(
    items: &'a [FeedItem],
    selected_source: &str,
    filter_text: &str,
) -> Vec<&'a FeedItem> {
    let normalized_filter = filter_text.trim().to_lowercase();
    items
        .iter()
        .filter(|item| {
            let source_matches =
                selected_source == ALL_SOURCES || item.source_ids.contains(selected_source);
            let query_matches = normalized_filter.is_empty()
                || item
                    .title
                    .to_lowercase()
                    .contains(normalized_filter.as_str())
                || item
                    .source_ids
                    .iter()
                    .any(|source| source.to_lowercase().contains(normalized_filter.as_str()));
            source_matches && query_matches
        })
        .collect()
}

/// The same visible rows drive rendering, keyboard navigation and selection
/// retention after a snapshot is replaced.
pub(crate) fn filtered_items_for_state(state: &State) -> Vec<&FeedItem> {
    if matches!(
        state.workspace,
        Workspace::ReadingList | Workspace::Later | Workspace::Hidden
    ) {
        let mut items: Vec<_> = state
            .reader_list_items()
            .into_iter()
            .filter(|item| {
                let active = match state.workspace {
                    Workspace::ReadingList => {
                        state.article_action_active(item, ReadingStatus::Saved)
                    }
                    Workspace::Later => state.article_later_at(item).is_some(),
                    Workspace::Hidden => state.article_action_active(item, ReadingStatus::Hidden),
                    _ => unreachable!("reading workspace"),
                };
                active
                    && filtered_items(
                        std::slice::from_ref(*item),
                        ALL_SOURCES,
                        &state.filter_text.text,
                    )
                    .len()
                        == 1
            })
            .collect();
        if state.workspace == Workspace::Later {
            // The SQLite list is ordered by decision time and canonical identity.
            items.sort_by(|left, right| {
                state
                    .article_later_at(right)
                    .cmp(&state.article_later_at(left))
                    .then_with(|| left.id.cmp(&right.id))
            });
        }
        return items;
    }
    let source = if state.workspace == Workspace::Feed && state.retained_feed_source_fallback {
        ALL_SOURCES
    } else {
        &state.selected_source
    };
    let columns = (state.workspace == Workspace::Feed
        && state.feed_column_filter != FeedColumnFilter::All)
        .then(|| FeedColumnIndex::new(state.displayed_source_catalog.as_ref()));
    let types = (state.workspace == Workspace::Feed
        && state.feed_type_filter != FeedTypeFilter::All)
        .then(|| FeedTypeIndex::new(state.displayed_source_catalog.as_ref()));
    filtered_items(&state.feed_items, source, &state.filter_text.text)
        .into_iter()
        .filter(|item| {
            columns
                .as_ref()
                .is_none_or(|columns| columns.item_column(item) == state.feed_column_filter)
        })
        .filter(|item| {
            types
                .as_ref()
                .is_none_or(|types| types.item_type(item) == state.feed_type_filter)
        })
        .filter(|item| {
            let hidden = state.article_action_active(item, ReadingStatus::Hidden);
            let saved = state.article_action_active(item, ReadingStatus::Saved);
            match state.workspace {
                Workspace::Feed | Workspace::Discover | Workspace::History => !hidden,
                Workspace::ReadingList => saved,
                Workspace::Later => state.article_later_at(item).is_some(),
                Workspace::Hidden => hidden,
            }
        })
        .collect()
}

impl State {
    /// Drop a selection only when the newly displayed snapshot filters it out.
    pub(crate) fn retain_visible_feed_selection(&mut self) {
        if self.selected_item.as_ref().is_some_and(|id| {
            !filtered_items_for_state(self)
                .iter()
                .any(|item| &item.id == id)
        }) {
            self.selected_item = None;
        }
    }
}
