//! Local filter metadata derived from a validated source directory.

use siftivra_contract::{SourcesData, canonical_batch_source_id};
use siftivra_core::vnext::feed::{
    FeedCatalog, FeedColumn, FeedSourceClassification, FeedSourceType,
};

const MAX_COLUMN_ID_LENGTH: usize = 160;
const MAX_COLUMN_NAME_LENGTH: usize = 500;

/// Preserve source-level classifications and explicit column names. Aliases
/// may disagree about either field, so resolve the two fields independently.
pub(super) fn classify(directory: &SourcesData) -> FeedCatalog {
    let mut catalog = FeedCatalog::default();
    for column in &directory.columns {
        if valid_column_id(&column.id) {
            let label = if valid_column_name(&column.name) {
                &column.name
            } else {
                &column.id
            };
            catalog.columns.insert(column.id.clone(), label.clone());
        }
    }
    for source in &directory.sources {
        if let Some(id) = &source.column
            && valid_column_id(id)
        {
            let label = source
                .column_name
                .as_ref()
                .filter(|name| valid_column_name(name))
                .unwrap_or(id);
            catalog
                .columns
                .entry(id.clone())
                .or_insert_with(|| label.clone());
        }
        if source.disabled {
            continue;
        }
        let column = match source.column.as_deref() {
            Some(id) if valid_column_id(id) => FeedColumn::Named(id.to_owned()),
            Some(_) => FeedColumn::Unknown,
            None => FeedColumn::Uncategorized,
        };
        let source_type = match source.source_type.as_str() {
            "normal" => FeedSourceType::Normal,
            "hottest" => FeedSourceType::Hottest,
            "realtime" => FeedSourceType::Realtime,
            _ => FeedSourceType::Unknown,
        };
        catalog
            .sources
            .entry(canonical_batch_source_id(&source.id).to_owned())
            .and_modify(|previous| {
                if previous.column != column {
                    previous.column = FeedColumn::Unknown;
                }
                if previous.source_type != source_type {
                    previous.source_type = FeedSourceType::Unknown;
                }
            })
            .or_insert(FeedSourceClassification {
                column,
                source_type,
            });
    }
    catalog
}

fn valid_column_id(id: &str) -> bool {
    !id.is_empty()
        && id.encode_utf16().count() <= MAX_COLUMN_ID_LENGTH
        && id
            .chars()
            .all(|character| !character.is_control() && !character.is_whitespace())
}

fn valid_column_name(name: &str) -> bool {
    !name.trim().is_empty()
        && name.encode_utf16().count() <= MAX_COLUMN_NAME_LENGTH
        && name.chars().all(|character| !character.is_control())
}

#[cfg(test)]
mod tests;
