//! Metadata from one validated source-directory response.
//!
//! Source options are used by the sidebar. The full catalog also retains the
//! reported columns and source references from the complete directory.

use std::collections::BTreeSet;

use siftivra_contract::{SourceMetadataColumn, SourcesData, SourcesResponse};

use super::SourceOption;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CatalogSource {
    pub id: String,
    pub name: String,
    pub title: Option<String>,
    pub disabled: bool,
    pub column: Option<String>,
    pub column_name: Option<String>,
    pub source_type: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceCatalog {
    pub sources: Vec<CatalogSource>,
    pub columns: Vec<SourceMetadataColumn>,
}

/// Checks directory-wide relationships before disabled sources are filtered.
/// A column may be new to this client, but its references must identify real
/// entries in this response.
pub(crate) fn validate_directory(response: &SourcesResponse) -> Result<(), String> {
    let sources = &response.data.sources;
    let columns = &response.data.columns;
    let ids = sources
        .iter()
        .map(|source| source.id.as_str())
        .collect::<BTreeSet<_>>();
    if response.meta.redirect_count
        != sources
            .iter()
            .filter(|source| source.redirect_to.is_some())
            .count()
        || response.meta.disabled_count != sources.iter().filter(|source| source.disabled).count()
    {
        return Err("remote sources response has inconsistent source counts".into());
    }
    if sources.iter().any(|source| {
        source
            .redirect_to
            .as_deref()
            .is_some_and(|target| target == source.id || !ids.contains(target))
    }) {
        return Err("remote sources response contains an invalid redirect target".into());
    }
    let mut column_ids = BTreeSet::new();
    for column in columns {
        if !column_ids.insert(column.id.as_str()) {
            return Err("remote sources response contains duplicate columns".into());
        }
        let mut members = BTreeSet::new();
        if column
            .source_ids
            .iter()
            .any(|id| !members.insert(id.as_str()) || !ids.contains(id.as_str()))
        {
            return Err("remote sources response contains invalid column references".into());
        }
    }
    Ok(())
}

impl From<SourcesData> for SourceCatalog {
    fn from(data: SourcesData) -> Self {
        Self {
            sources: data
                .sources
                .into_iter()
                .map(|source| CatalogSource {
                    id: source.id,
                    name: source.name,
                    title: source.title,
                    disabled: source.disabled,
                    column: source.column,
                    column_name: source.column_name,
                    source_type: source.source_type,
                })
                .collect(),
            columns: data.columns,
        }
    }
}

impl SourceCatalog {
    /// Unknown sources remain distinct from known sources without a column.
    #[cfg(test)]
    pub fn source(&self, id: &str) -> Option<&CatalogSource> {
        self.sources.iter().find(|source| source.id == id)
    }

    pub fn options(&self) -> Vec<SourceOption> {
        self.sources
            .iter()
            .filter(|source| !source.disabled)
            .map(|source| SourceOption {
                id: source.id.clone(),
                name: source
                    .title
                    .as_ref()
                    .filter(|title| !title.trim().is_empty())
                    .unwrap_or(&source.name)
                    .clone(),
            })
            .collect()
    }
}
