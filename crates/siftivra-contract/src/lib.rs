//! Validated wire DTOs for the read-only LatestNews v1 discovery endpoints.
//!
//! Deserialization only creates typed values. Callers must run the explicit
//! validators before using a response to update application state.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

const MAX_ID_LENGTH: usize = 160;
const MAX_NAME_LENGTH: usize = 500;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: Option<String>,
    pub source_id: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct NodeResponse {
    pub data: NodeData,
    pub meta: NodeMeta,
    pub errors: Vec<ApiError>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeData {
    pub node: NodeIdentity,
    pub api_base_path: String,
    pub endpoints: std::collections::BTreeMap<String, String>,
    #[serde(default)]
    pub connections: serde_json::Value,
    #[serde(default)]
    pub sources: Vec<SourceMetadataItem>,
    #[serde(default)]
    pub columns: Vec<SourceMetadataColumn>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NodeIdentity {
    pub id: String,
    pub name: String,
    pub version: String,
    pub homepage: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeMeta {
    pub generated_at: f64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourcesResponse {
    pub data: SourcesData,
    pub meta: SourcesMeta,
    #[serde(default)]
    pub errors: Vec<ApiError>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourcesData {
    pub sources: Vec<SourceMetadataItem>,
    #[serde(default)]
    pub columns: Vec<SourceMetadataColumn>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourcesMeta {
    pub generated_at: f64,
    pub source_count: usize,
    pub redirect_count: usize,
    pub disabled_count: usize,
    pub column_count: usize,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BatchResponse {
    pub data: BatchData,
    pub meta: BatchMeta,
    #[serde(default)]
    pub errors: Vec<ApiError>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct BatchData {
    pub items: Vec<ArticleItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchMeta {
    pub limit: usize,
    #[serde(default)]
    pub since: Option<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub types: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArticleItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub published_at: String,
    pub source_id: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMetadataItem {
    pub id: String,
    pub name: String,
    pub interval: f64,
    pub color: String,
    #[serde(rename = "type")]
    pub source_type: String,
    pub disabled: bool,
    pub column: Option<String>,
    pub column_name: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub home: Option<String>,
    pub redirect_to: Option<String>,
    pub disable_reason: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMetadataColumn {
    pub id: String,
    pub name: String,
    pub source_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValidationError {
    InvalidNodeIdentity,
    InvalidNodeHomepage,
    InvalidNodeMeta,
    DuplicateSourceId,
    InvalidSourceId,
    InvalidSourceName,
    InvalidSourceInterval,
    InvalidSourceHome,
    InvalidSourceMeta,
    InvalidBatchMeta,
    InvalidBatchItemCount,
    InvalidItemId,
    InvalidItemTitle,
    InvalidItemUrl,
    InvalidItemPublishedAt,
    InvalidItemSourceId,
}

impl NodeResponse {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !valid_id(&self.data.node.id) || self.data.node.name.trim().is_empty() {
            return Err(ValidationError::InvalidNodeIdentity);
        }
        if self.data.node.version.trim().is_empty() {
            return Err(ValidationError::InvalidNodeIdentity);
        }
        if let Some(homepage) = &self.data.node.homepage
            && !valid_http_url(homepage)
        {
            return Err(ValidationError::InvalidNodeHomepage);
        }
        if !self.meta.generated_at.is_finite() || self.meta.generated_at < 0.0 {
            return Err(ValidationError::InvalidNodeMeta);
        }
        validate_source_items(&self.data.sources)
    }
}

impl SourcesResponse {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !self.meta.generated_at.is_finite() || self.meta.generated_at < 0.0 {
            return Err(ValidationError::InvalidSourceMeta);
        }
        if self.meta.source_count != self.data.sources.len()
            || self.meta.column_count != self.data.columns.len()
        {
            return Err(ValidationError::InvalidSourceMeta);
        }
        validate_source_items(&self.data.sources)
    }
}

impl BatchResponse {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.meta.limit > 100 {
            return Err(ValidationError::InvalidBatchMeta);
        }
        if self.data.items.len() > 100 {
            return Err(ValidationError::InvalidBatchItemCount);
        }
        if self.data.items.len() > self.meta.limit {
            return Err(ValidationError::InvalidBatchMeta);
        }
        for item in &self.data.items {
            item.validate()?;
        }
        Ok(())
    }
}

impl ArticleItem {
    fn validate(&self) -> Result<(), ValidationError> {
        if !valid_id(&self.id) {
            return Err(ValidationError::InvalidItemId);
        }
        if self.title.trim().is_empty() || self.title.chars().count() > MAX_NAME_LENGTH {
            return Err(ValidationError::InvalidItemTitle);
        }
        if !valid_http_url(&self.url) {
            return Err(ValidationError::InvalidItemUrl);
        }
        if self.published_at.trim().is_empty() {
            return Err(ValidationError::InvalidItemPublishedAt);
        }
        if !valid_id(&self.source_id) {
            return Err(ValidationError::InvalidItemSourceId);
        }
        Ok(())
    }
}

fn validate_source_items(items: &[SourceMetadataItem]) -> Result<(), ValidationError> {
    let mut ids = std::collections::BTreeSet::new();
    for item in items {
        if !valid_id(&item.id) || !ids.insert(item.id.as_str()) {
            return Err(if ids.contains(item.id.as_str()) {
                ValidationError::DuplicateSourceId
            } else {
                ValidationError::InvalidSourceId
            });
        }
        if item.name.trim().is_empty() || item.name.chars().count() > MAX_NAME_LENGTH {
            return Err(ValidationError::InvalidSourceName);
        }
        if !item.interval.is_finite() || item.interval < 0.0 {
            return Err(ValidationError::InvalidSourceInterval);
        }
        if let Some(home) = &item.home
            && !valid_http_url(home)
        {
            return Err(ValidationError::InvalidSourceHome);
        }
    }
    Ok(())
}

fn valid_id(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.chars().count() <= MAX_ID_LENGTH
        && trimmed
            .chars()
            .all(|ch| !ch.is_control() && !ch.is_whitespace())
}

fn valid_http_url(value: &str) -> bool {
    let trimmed = value.trim();
    let Some((scheme, remainder)) = trimmed.split_once("://") else {
        return false;
    };
    (scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        && !remainder.is_empty()
        && !remainder.chars().any(char::is_whitespace)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(id: &str, home: Option<&str>) -> SourceMetadataItem {
        SourceMetadataItem {
            id: id.into(),
            name: "Example source".into(),
            interval: 60.0,
            color: "primary".into(),
            source_type: "normal".into(),
            disabled: false,
            column: None,
            column_name: None,
            title: None,
            description: None,
            home: home.map(str::to_owned),
            redirect_to: None,
            disable_reason: None,
        }
    }

    fn sources_response(items: Vec<SourceMetadataItem>) -> SourcesResponse {
        SourcesResponse {
            meta: SourcesMeta {
                generated_at: 1_780_000_000_000.0,
                source_count: items.len(),
                redirect_count: 0,
                disabled_count: 0,
                column_count: 0,
            },
            data: SourcesData {
                sources: items,
                columns: Vec::new(),
            },
            errors: Vec::new(),
        }
    }

    #[test]
    fn node_requires_non_empty_identity_and_version() {
        let response = NodeResponse {
            data: NodeData {
                node: NodeIdentity {
                    id: "node-a".into(),
                    name: "LatestNews".into(),
                    version: "1.0.0".into(),
                    homepage: Some("https://news.example.test".into()),
                },
                api_base_path: "/api".into(),
                endpoints: std::collections::BTreeMap::new(),
                connections: serde_json::Value::Null,
                sources: Vec::new(),
                columns: Vec::new(),
            },
            meta: NodeMeta {
                generated_at: 1_780_000_000_000.0,
            },
            errors: Vec::new(),
        };
        assert_eq!(response.validate(), Ok(()));

        let mut invalid = response;
        invalid.data.node.version.clear();
        assert_eq!(
            invalid.validate(),
            Err(ValidationError::InvalidNodeIdentity)
        );
    }

    #[test]
    fn wire_fields_use_latestnews_camel_case_names() {
        let response: SourcesResponse = serde_json::from_str(
            r#"{
                "data": {
                    "sources": [{
                        "id": "rss",
                        "name": "Example source",
                        "interval": 60,
                        "color": "primary",
                        "type": "normal",
                        "disabled": false,
                        "columnName": "Technology",
                        "home": "https://example.test"
                    }],
                    "columns": [{"id": "tech", "name": "Technology", "sourceIds": ["rss"]}]
                },
                "meta": {
                    "generatedAt": 1780000000000,
                    "sourceCount": 1,
                    "redirectCount": 0,
                    "disabledCount": 0,
                    "columnCount": 1
                },
                "errors": []
            }"#,
        )
        .unwrap();
        assert_eq!(
            response.data.sources[0].column_name.as_deref(),
            Some("Technology")
        );
        assert_eq!(response.data.columns[0].source_ids, ["rss"]);
        assert_eq!(response.validate(), Ok(()));
    }

    #[test]
    fn sources_accept_a_valid_empty_catalog() {
        assert_eq!(sources_response(Vec::new()).validate(), Ok(()));
    }

    #[test]
    fn sources_reject_duplicate_ids_and_invalid_home_urls() {
        let duplicate = sources_response(vec![source("rss", None), source("rss", None)]);
        assert_eq!(
            duplicate.validate(),
            Err(ValidationError::DuplicateSourceId)
        );

        let invalid_home = sources_response(vec![source("rss", Some("javascript:alert(1)"))]);
        assert_eq!(
            invalid_home.validate(),
            Err(ValidationError::InvalidSourceHome)
        );
    }

    #[test]
    fn source_ids_and_home_urls_are_bounded() {
        let invalid_id = sources_response(vec![source("bad id", Some("https://example.test"))]);
        assert_eq!(invalid_id.validate(), Err(ValidationError::InvalidSourceId));

        let invalid_home = sources_response(vec![source("rss", Some("https://example.test/a b"))]);
        assert_eq!(
            invalid_home.validate(),
            Err(ValidationError::InvalidSourceHome)
        );
    }

    #[test]
    fn batch_decodes_camel_case_article_fields_and_accepts_valid_item() {
        let response: BatchResponse = serde_json::from_str(
            r#"{
                "data": {"items": [{
                    "id": "article-1",
                    "title": "A useful article",
                    "url": "https://example.test/article-1",
                    "publishedAt": "2026-12-20T00:00:00Z",
                    "sourceId": "rss"
                }]},
                "meta": {"limit": 20, "since": "2026-12-19T00:00:00Z"},
                "errors": []
            }"#,
        )
        .unwrap();

        assert_eq!(response.data.items[0].source_id, "rss");
        assert_eq!(response.validate(), Ok(()));
    }

    #[test]
    fn batch_rejects_non_http_article_url() {
        let response = BatchResponse {
            data: BatchData {
                items: vec![ArticleItem {
                    id: "article-1".into(),
                    title: "A useful article".into(),
                    url: "javascript:alert(1)".into(),
                    published_at: "2026-12-20T00:00:00Z".into(),
                    source_id: "rss".into(),
                }],
            },
            meta: BatchMeta {
                limit: 20,
                since: None,
                columns: Vec::new(),
                types: Vec::new(),
            },
            errors: Vec::new(),
        };

        assert_eq!(response.validate(), Err(ValidationError::InvalidItemUrl));
    }

    #[test]
    fn batch_rejects_more_than_one_hundred_items() {
        let item = ArticleItem {
            id: "article-1".into(),
            title: "A useful article".into(),
            url: "https://example.test/article-1".into(),
            published_at: "2026-12-20T00:00:00Z".into(),
            source_id: "rss".into(),
        };
        let response = BatchResponse {
            data: BatchData {
                items: vec![item; 101],
            },
            meta: BatchMeta {
                limit: 100,
                since: None,
                columns: Vec::new(),
                types: Vec::new(),
            },
            errors: Vec::new(),
        };

        assert_eq!(
            response.validate(),
            Err(ValidationError::InvalidBatchItemCount)
        );
    }
}
