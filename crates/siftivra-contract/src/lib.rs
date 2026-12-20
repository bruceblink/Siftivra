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

/// The status of one source response returned by LatestNews.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceStatus {
    Success,
    Cache,
    DegradedCache,
    StaleCache,
    Empty,
}

/// One normalized news row in a source response.
///
/// LatestNews accepts string or numeric identifiers and timestamps. Keeping
/// those wire values as JSON values preserves both forms for the reducer.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub id: serde_json::Value,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub mobile_url: Option<String>,
    #[serde(default)]
    pub pub_date: Option<serde_json::Value>,
    #[serde(default)]
    pub extra: Option<serde_json::Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceResponse {
    pub id: String,
    pub status: SourceStatus,
    #[serde(default)]
    pub name: Option<String>,
    pub updated_time: serde_json::Value,
    pub items: Vec<NewsItem>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceItemsMeta {
    pub generated_at: f64,
    pub source_id: String,
    pub status: SourceStatus,
    pub item_count: usize,
    pub unfiltered_item_count: usize,
    #[serde(default)]
    pub since: Option<serde_json::Value>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourceItemsResponse {
    pub data: SourceResponse,
    pub meta: SourceItemsMeta,
    #[serde(default)]
    pub errors: Vec<ApiError>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFilters {
    #[serde(default)]
    pub source_ids: Vec<String>,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub types: Vec<String>,
    #[serde(default)]
    pub since: Option<serde_json::Value>,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchMeta {
    pub generated_at: f64,
    pub requested_source_count: usize,
    pub resolved_source_count: usize,
    pub partial: bool,
    #[serde(default)]
    pub omitted_source_ids: Vec<String>,
    pub item_count: usize,
    pub unfiltered_item_count: usize,
    pub filters: BatchFilters,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourceBatchResponse {
    pub data: Vec<SourceResponse>,
    pub meta: BatchMeta,
    #[serde(default)]
    pub errors: Vec<ApiError>,
}

/// Compatibility name retained for callers of the earlier batch DTO.
pub type BatchResponse = SourceBatchResponse;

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

impl SourceResponse {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !valid_id(&self.id) {
            return Err(ValidationError::InvalidSourceId);
        }
        if let Some(name) = &self.name
            && (name.trim().is_empty() || name.chars().count() > MAX_NAME_LENGTH)
        {
            return Err(ValidationError::InvalidSourceName);
        }
        if !valid_wire_date(&self.updated_time) {
            return Err(ValidationError::InvalidSourceMeta);
        }
        if matches!(self.status, SourceStatus::Empty) && !self.items.is_empty() {
            return Err(ValidationError::InvalidBatchMeta);
        }
        for item in &self.items {
            item.validate()?;
        }
        Ok(())
    }
}

impl NewsItem {
    fn validate(&self) -> Result<(), ValidationError> {
        if !valid_wire_id(&self.id) {
            return Err(ValidationError::InvalidItemId);
        }
        if self.title.trim().is_empty() || self.title.chars().count() > MAX_NAME_LENGTH {
            return Err(ValidationError::InvalidItemTitle);
        }
        if !valid_http_url(&self.url) {
            return Err(ValidationError::InvalidItemUrl);
        }
        if let Some(mobile_url) = &self.mobile_url
            && !valid_http_url(mobile_url)
        {
            return Err(ValidationError::InvalidItemUrl);
        }
        if let Some(pub_date) = &self.pub_date
            && !valid_wire_date(pub_date)
        {
            return Err(ValidationError::InvalidItemPublishedAt);
        }
        Ok(())
    }
}

impl SourceItemsResponse {
    pub fn validate(&self) -> Result<(), ValidationError> {
        self.data.validate()?;
        if !self.meta.generated_at.is_finite()
            || self.meta.generated_at < 0.0
            || self.meta.source_id != self.data.id
            || self.meta.status != self.data.status
            || self.meta.item_count != self.data.items.len()
            || self.meta.unfiltered_item_count < self.meta.item_count
            || self
                .meta
                .limit
                .is_some_and(|limit| self.meta.item_count > limit)
        {
            return Err(ValidationError::InvalidBatchMeta);
        }
        Ok(())
    }
}

impl SourceBatchResponse {
    pub fn validate(&self) -> Result<(), ValidationError> {
        if !self.meta.generated_at.is_finite()
            || self.meta.generated_at < 0.0
            || self.data.len() > 100
            || self.meta.resolved_source_count != self.data.len()
            || self.meta.item_count
                != self
                    .data
                    .iter()
                    .map(|source| source.items.len())
                    .sum::<usize>()
            || self.meta.unfiltered_item_count < self.meta.item_count
            || self
                .meta
                .filters
                .limit
                .is_some_and(|limit| self.data.iter().any(|source| source.items.len() > limit))
        {
            if self.data.len() > 100 {
                return Err(ValidationError::InvalidBatchItemCount);
            }
            return Err(ValidationError::InvalidBatchMeta);
        }
        if self.errors.len() > 512
            || self
                .errors
                .iter()
                .any(|error| error.message.chars().count() > 1024)
        {
            return Err(ValidationError::InvalidBatchMeta);
        }

        let mut returned_ids = std::collections::BTreeSet::new();
        for source in &self.data {
            if !valid_id(&source.id) || !returned_ids.insert(source.id.as_str()) {
                return Err(ValidationError::InvalidBatchMeta);
            }
            source.validate()?;
        }

        let mut selected_ids = std::collections::BTreeSet::new();
        for source_id in &self.meta.filters.source_ids {
            if !valid_id(source_id) || !selected_ids.insert(source_id.as_str()) {
                return Err(ValidationError::InvalidBatchMeta);
            }
        }
        let mut omitted_ids = std::collections::BTreeSet::new();
        for source_id in &self.meta.omitted_source_ids {
            if !valid_id(source_id) || !omitted_ids.insert(source_id.as_str()) {
                return Err(ValidationError::InvalidBatchMeta);
            }
        }

        if returned_ids
            .iter()
            .any(|source_id| !selected_ids.contains(source_id))
            || omitted_ids
                .iter()
                .any(|source_id| !selected_ids.contains(source_id))
            || returned_ids.intersection(&omitted_ids).next().is_some()
            || returned_ids.union(&omitted_ids).ne(&selected_ids)
            || self.meta.requested_source_count < selected_ids.len()
            || self.meta.resolved_source_count != returned_ids.len()
            || (!self.meta.partial
                && (!omitted_ids.is_empty()
                    || !self.errors.is_empty()
                    || self.meta.requested_source_count != self.meta.resolved_source_count))
        {
            return Err(ValidationError::InvalidBatchMeta);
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

fn valid_wire_id(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => valid_id(value),
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|value| value.is_finite()),
        _ => false,
    }
}

fn valid_wire_date(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(value) => {
            !value.trim().is_empty() && value.chars().count() <= 128
        }
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|value| value.is_finite()),
        _ => false,
    }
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
    fn batch_decodes_real_source_response_fixture_and_meta() {
        let response: BatchResponse = serde_json::from_str(
            r#"{
                "data": [{
                    "id": "rss",
                    "status": "success",
                    "updatedTime": 1780000000000,
                    "items": [{
                        "id": 123,
                        "title": "A useful article",
                        "url": "https://example.test/article-1",
                        "pubDate": "2026-12-20T00:00:00Z"
                    }]
                }],
                "meta": {
                    "generatedAt": 1780000000000,
                    "requestedSourceCount": 1,
                    "resolvedSourceCount": 1,
                    "partial": false,
                    "omittedSourceIds": [],
                    "itemCount": 1,
                    "unfilteredItemCount": 1,
                    "filters": {
                        "sourceIds": ["rss"],
                        "columns": [],
                        "types": [],
                        "since": 1780000000000,
                        "limit": 20
                    }
                },
                "errors": []
            }"#,
        )
        .unwrap();

        assert_eq!(response.data[0].id, "rss");
        assert_eq!(response.data[0].status, SourceStatus::Success);
        assert_eq!(response.data[0].items[0].id, serde_json::json!(123));
        assert_eq!(response.meta.filters.source_ids, ["rss"]);
        assert_eq!(response.meta.item_count, 1);
        assert_eq!(response.validate(), Ok(()));
    }

    fn batch_meta(item_count: usize, resolved_source_count: usize) -> BatchMeta {
        BatchMeta {
            generated_at: 1_780_000_000_000.0,
            requested_source_count: resolved_source_count,
            resolved_source_count,
            partial: false,
            omitted_source_ids: Vec::new(),
            item_count,
            unfiltered_item_count: item_count,
            filters: BatchFilters {
                source_ids: vec!["rss".into()],
                columns: Vec::new(),
                types: Vec::new(),
                since: None,
                limit: Some(100),
            },
        }
    }

    fn valid_source_response(id: &str) -> SourceResponse {
        SourceResponse {
            id: id.into(),
            status: SourceStatus::Success,
            name: None,
            updated_time: serde_json::json!(1_780_000_000_000_u64),
            items: Vec::new(),
        }
    }

    #[test]
    fn batch_rejects_non_http_news_item_url() {
        let response = BatchResponse {
            data: vec![SourceResponse {
                id: "rss".into(),
                status: SourceStatus::Success,
                name: None,
                updated_time: serde_json::json!(1_780_000_000_000_u64),
                items: vec![NewsItem {
                    id: serde_json::json!("article-1"),
                    title: "A useful article".into(),
                    url: "javascript:alert(1)".into(),
                    mobile_url: None,
                    pub_date: Some(serde_json::json!("2026-12-20T00:00:00Z")),
                    extra: None,
                }],
            }],
            meta: batch_meta(1, 1),
            errors: Vec::new(),
        };

        assert_eq!(response.validate(), Err(ValidationError::InvalidItemUrl));
    }

    #[test]
    fn batch_rejects_more_than_one_hundred_sources() {
        let source = valid_source_response("rss");
        let response = BatchResponse {
            data: vec![source; 101],
            meta: batch_meta(0, 101),
            errors: Vec::new(),
        };

        assert_eq!(
            response.validate(),
            Err(ValidationError::InvalidBatchItemCount)
        );
    }

    #[test]
    fn batch_rejects_duplicate_or_unselected_source_ids() {
        let mut meta = batch_meta(0, 2);
        meta.partial = true;
        let response = BatchResponse {
            data: vec![valid_source_response("rss"), valid_source_response("rss")],
            meta,
            errors: Vec::new(),
        };

        assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));
    }

    #[test]
    fn complete_batch_rejects_omitted_sources_and_errors() {
        let mut meta = batch_meta(0, 2);
        meta.filters.source_ids = vec!["rss".into(), "other".into()];
        meta.omitted_source_ids = vec!["other".into()];
        let response = BatchResponse {
            data: vec![valid_source_response("rss")],
            meta,
            errors: vec![ApiError {
                code: Some("temporary".into()),
                source_id: Some("other".into()),
                message: "source unavailable".into(),
            }],
        };

        assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));
    }

    #[test]
    fn batch_rejects_oversized_error_payloads() {
        let mut response = BatchResponse {
            data: vec![valid_source_response("rss")],
            meta: batch_meta(0, 1),
            errors: Vec::new(),
        };
        response.errors = vec![
            ApiError {
                code: None,
                source_id: None,
                message: "error".into(),
            };
            513
        ];

        assert_eq!(response.validate(), Err(ValidationError::InvalidBatchMeta));
    }
}
