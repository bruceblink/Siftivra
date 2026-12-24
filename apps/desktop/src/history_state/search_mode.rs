use siftivra_contract::ArticleSearchMode;

use crate::state::{State, Workspace};

impl State {
    /// Describes the mode of the displayed results, including saved results.
    pub(crate) fn history_search_mode_label(&self) -> Option<&'static str> {
        if self.workspace != Workspace::History {
            return None;
        }
        self.history_search_mode.map(|mode| match mode {
            ArticleSearchMode::Fts => "Results search mode: FTS",
            ArticleSearchMode::Like => "Results search mode: LIKE",
            ArticleSearchMode::Unavailable => "Results search mode: unavailable",
        })
    }
}
