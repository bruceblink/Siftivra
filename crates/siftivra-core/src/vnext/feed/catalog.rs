//! Source metadata retained with one accepted Feed snapshot.

use std::collections::BTreeMap;
use std::fmt;

/// Catalog values are supplied by the host for the same scope as the query.
/// Debug output contains counts only.
#[derive(Clone, Default)]
pub struct FeedCatalog {
    pub columns: BTreeMap<String, String>,
    pub sources: BTreeMap<String, FeedSourceClassification>,
}

impl fmt::Debug for FeedCatalog {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FeedCatalog")
            .field("column_count", &self.columns.len())
            .field("source_count", &self.sources.len())
            .finish()
    }
}

/// Classification of the representative source of a displayed article.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FeedSourceClassification {
    pub column: FeedColumn,
    pub source_type: FeedSourceType,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FeedColumn {
    Named(String),
    Uncategorized,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FeedSourceType {
    Normal,
    Hottest,
    Realtime,
    Unknown,
}
