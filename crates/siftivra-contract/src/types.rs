use serde::{Deserialize, Serialize};

/// Deserializes an optional response field while preserving the wire contract:
/// an omitted field maps to `None`, but an explicit JSON `null` is rejected.
/// LatestNews marks these fields as Zod `.optional()`, which has this behavior.
fn deserialize_optional_non_null<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    struct OptionalNonNullVisitor<T>(std::marker::PhantomData<fn() -> T>);

    impl<'de, T> serde::de::Visitor<'de> for OptionalNonNullVisitor<T>
    where
        T: serde::Deserialize<'de>,
    {
        type Value = Option<T>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("a non-null optional value")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E>
        where
            E: serde::de::Error,
        {
            Err(E::custom("explicit null is not allowed"))
        }

        fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
        where
            D: serde::Deserializer<'de>,
        {
            T::deserialize(deserializer).map(Some)
        }
    }

    deserializer.deserialize_option(OptionalNonNullVisitor(std::marker::PhantomData))
}

pub(crate) const MAX_ID_LENGTH: usize = 160;
pub(crate) const MAX_NAME_LENGTH: usize = 500;

/// LatestNews source endpoints clamp positive item limits to this value.
pub const MAX_SOURCE_ITEMS_LIMIT: usize = 100;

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
    #[serde(
        default,
        deserialize_with = "deserialize_optional_non_null",
        skip_serializing_if = "Option::is_none"
    )]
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
    #[serde(default, deserialize_with = "deserialize_optional_non_null")]
    pub since: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "deserialize_optional_non_null")]
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourceItemsResponse {
    pub data: SourceResponse,
    pub meta: SourceItemsMeta,
    pub errors: Vec<ApiError>,
}

/// Caller-owned context for validating one source-items response.
///
/// `expected_source_id` is the source ID selected for the URL path. Legacy
/// aliases are resolved against the pinned LatestNews redirect IDs when the
/// validated response echoes its canonical ID.
/// `since` and `limit` are the values sent by the caller before response echo
/// validation. They are kept as wire JSON so the shared since normalizer can
/// apply the same seconds/date rules used by request construction.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceItemsRequest {
    pub expected_source_id: String,
    pub since: Option<serde_json::Value>,
    /// The caller's requested limit. Values greater than
    /// [`MAX_SOURCE_ITEMS_LIMIT`] remain visible here and are clamped only by
    /// [`Self::effective_limit`] when constructing or validating the request.
    pub limit: Option<usize>,
    /// Requests a fresh source read when true. The response does not echo it.
    pub latest: bool,
}

impl SourceItemsRequest {
    /// Returns the limit used on the LatestNews wire and in response echo
    /// validation without changing the caller's requested value.
    pub fn effective_limit(&self) -> Option<usize> {
        self.limit.map(|limit| limit.min(MAX_SOURCE_ITEMS_LIMIT))
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchFilters {
    pub source_ids: Vec<String>,
    pub columns: Vec<String>,
    pub types: Vec<String>,
    #[serde(default, deserialize_with = "deserialize_optional_non_null")]
    pub since: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "deserialize_optional_non_null")]
    pub limit: Option<usize>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchMeta {
    pub generated_at: f64,
    pub requested_source_count: usize,
    pub resolved_source_count: usize,
    pub partial: bool,
    pub omitted_source_ids: Vec<String>,
    pub item_count: usize,
    pub unfiltered_item_count: usize,
    pub filters: BatchFilters,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SourceBatchResponse {
    pub data: Vec<SourceResponse>,
    pub meta: BatchMeta,
    pub errors: Vec<ApiError>,
}

/// Caller-owned context for validating a batch response echo.
#[derive(Clone, Debug, PartialEq)]
pub struct SourceBatchRequest {
    pub source_ids: Vec<String>,
    pub columns: Vec<String>,
    pub types: Vec<String>,
    pub since: Option<serde_json::Value>,
    pub limit: Option<usize>,
    /// Requests fresh source reads when true. The response does not echo it.
    pub latest: bool,
}

impl SourceBatchRequest {
    /// Returns the limit used on the LatestNews wire and in response echo
    /// validation without changing the caller's requested value.
    pub fn effective_limit(&self) -> Option<usize> {
        self.limit.map(|limit| limit.min(MAX_SOURCE_ITEMS_LIMIT))
    }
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
    InvalidItemExtra,
    InvalidItemSourceId,
}
