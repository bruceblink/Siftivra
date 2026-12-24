use crate::history::MAX_ARTICLE_MILLISECONDS;
use crate::history_since::normalize_history_since;

use super::types::*;

const MAX_SOURCE_ITEMS: usize = 30;
const MAX_BATCH_ITEMS: usize = 100;
const MAX_BATCH_UNFILTERED_ITEMS: usize = 3_000;
const MAX_BATCH_REQUESTED_SOURCES: usize = 512;
const MAX_BATCH_FILTER_ENTRIES: usize = 100;
const MAX_ERROR_COUNT: usize = 512;
const MAX_ERROR_MESSAGE_LENGTH: usize = 1_024;
const MAX_URL_LENGTH: usize = 4_096;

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
            && (name.trim().is_empty() || name.encode_utf16().count() > MAX_NAME_LENGTH)
        {
            return Err(ValidationError::InvalidSourceName);
        }
        if !valid_wire_date(&self.updated_time) {
            return Err(ValidationError::InvalidSourceMeta);
        }
        if self.items.len() > MAX_SOURCE_ITEMS {
            return Err(ValidationError::InvalidBatchMeta);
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
        if self.title.trim().is_empty() || self.title.encode_utf16().count() > MAX_NAME_LENGTH {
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
        if self.extra.as_ref().is_some_and(|extra| !valid_extra(extra)) {
            return Err(ValidationError::InvalidItemExtra);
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
            || self.data.items.len() > MAX_SOURCE_ITEMS
            || self.meta.unfiltered_item_count < self.meta.item_count
            || self.meta.unfiltered_item_count > MAX_SOURCE_ITEMS
            || self
                .meta
                .limit
                .is_some_and(|limit| self.meta.item_count > limit)
            || !valid_filter_since(self.meta.since.as_ref())
            || !validate_item_filter_window(
                &self.data.items,
                self.meta.since.as_ref(),
                self.meta.limit,
            )
            || !valid_errors(&self.errors)
        {
            return Err(ValidationError::InvalidBatchMeta);
        }
        Ok(())
    }

    /// Validates the response and the caller-owned path/query echo.
    pub fn validate_for_request(
        &self,
        request: &SourceItemsRequest,
    ) -> Result<(), ValidationError> {
        self.validate()?;
        let expected_source_id = request.expected_source_id.trim();
        if !valid_id(expected_source_id)
            || self.data.id != canonical_source_id(expected_source_id)
            || normalized_filter_since(request.since.as_ref()) != self.meta.since
            || self.meta.limit != request.effective_limit()
            || request.limit.is_some_and(|limit| limit == 0)
            || request
                .since
                .as_ref()
                .is_some_and(|since| normalize_history_since(since).is_none())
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
            || self.data.len() > MAX_BATCH_ITEMS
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
            || !valid_filter_since(self.meta.filters.since.as_ref())
            || !self.data.iter().all(|source| {
                validate_item_filter_window(
                    &source.items,
                    self.meta.filters.since.as_ref(),
                    self.meta.filters.limit,
                )
            })
            || self
                .data
                .iter()
                .any(|source| source.items.len() > MAX_SOURCE_ITEMS)
            || self.meta.unfiltered_item_count > MAX_BATCH_UNFILTERED_ITEMS
            || self.meta.requested_source_count > MAX_BATCH_REQUESTED_SOURCES
            || self.meta.filters.source_ids.len() > MAX_BATCH_FILTER_ENTRIES
            || self.meta.omitted_source_ids.len() > MAX_BATCH_FILTER_ENTRIES
            || self.meta.filters.columns.len() > MAX_BATCH_FILTER_ENTRIES
            || self.meta.filters.types.len() > MAX_BATCH_FILTER_ENTRIES
            || self
                .meta
                .filters
                .columns
                .iter()
                .any(|value| !valid_selector_text(value))
            || self
                .meta
                .filters
                .types
                .iter()
                .any(|value| !valid_selector_text(value))
        {
            if self.data.len() > MAX_BATCH_ITEMS {
                return Err(ValidationError::InvalidBatchItemCount);
            }
            return Err(ValidationError::InvalidBatchMeta);
        }
        if !valid_errors(&self.errors) {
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

    /// Validates the response and the caller-owned batch filter echo.
    pub fn validate_for_request(
        &self,
        request: &SourceBatchRequest,
    ) -> Result<(), ValidationError> {
        self.validate()?;
        let requested_source_ids = normalize_source_ids(&request.source_ids)?;
        let expected_source_ids: std::collections::BTreeSet<String> = requested_source_ids
            .iter()
            .map(|source_id| canonical_batch_source_id(source_id))
            .map(str::to_owned)
            .collect();
        let returned_source_ids = normalize_source_ids(&self.meta.filters.source_ids)?;
        let diagnosed_source_ids: std::collections::BTreeSet<&str> = self
            .errors
            .iter()
            .filter_map(|error| error.source_id.as_deref())
            .collect();
        let expected_columns = normalize_selector_echo(&request.columns);
        let returned_columns = normalize_selector_echo(&self.meta.filters.columns);
        let expected_types = normalize_selector_echo(&request.types);
        let returned_types = normalize_selector_echo(&self.meta.filters.types);
        let missing_explicit_source_count =
            expected_source_ids.difference(&returned_source_ids).count();
        let has_undocumented_missing_source = expected_source_ids
            .difference(&returned_source_ids)
            .any(|canonical_id| {
                !diagnosed_source_ids.contains(canonical_id.as_str())
                    && !requested_source_ids.iter().any(|requested_id| {
                        canonical_batch_source_id(requested_id) == canonical_id
                            && diagnosed_source_ids.contains(requested_id.as_str())
                    })
            });
        let has_unrelated_source_error = self.errors.iter().any(|error| {
            error.source_id.as_deref().is_some_and(|source_id| {
                !requested_source_ids.contains(source_id)
                    && !expected_source_ids.contains(source_id)
                    && !returned_source_ids.contains(source_id)
            })
        });
        // Column/type selectors are expanded by the remote catalog. In that
        // mode the response may contain more source IDs than the caller named;
        // an explicit source scope is strict only when no expanding selector
        // was sent.
        let explicit_source_scope = !expected_source_ids.is_empty()
            && expected_columns.is_empty()
            && expected_types.is_empty();
        let minimum_requested_source_count =
            returned_source_ids.len() + missing_explicit_source_count;
        let requested_source_count_mismatch = if explicit_source_scope {
            self.meta.requested_source_count != expected_source_ids.len()
        } else {
            self.meta.requested_source_count < minimum_requested_source_count
        };
        if (explicit_source_scope && !returned_source_ids.is_subset(&expected_source_ids))
            || has_undocumented_missing_source
            || requested_source_count_mismatch
            || expected_columns != returned_columns
            || expected_types != returned_types
            || normalized_filter_since(request.since.as_ref()) != self.meta.filters.since
            || self.meta.filters.limit != request.effective_limit()
            || has_unrelated_source_error
            || request.limit.is_some_and(|limit| limit == 0)
            || request
                .since
                .as_ref()
                .is_some_and(|since| normalize_history_since(since).is_none())
        {
            return Err(ValidationError::InvalidBatchMeta);
        }
        Ok(())
    }
}

fn valid_errors(errors: &[ApiError]) -> bool {
    errors.len() <= MAX_ERROR_COUNT
        && errors.iter().all(|error| {
            error.message.encode_utf16().count() <= MAX_ERROR_MESSAGE_LENGTH
                && error
                    .source_id
                    .as_ref()
                    .is_none_or(|source_id| valid_selector_text(source_id))
        })
}

fn valid_selector_text(value: &str) -> bool {
    value.encode_utf16().count() <= MAX_ID_LENGTH
}

fn normalized_filter_since(value: Option<&serde_json::Value>) -> Option<serde_json::Value> {
    value.and_then(normalize_history_since)
}

fn normalize_source_ids(
    values: &[String],
) -> Result<std::collections::BTreeSet<String>, ValidationError> {
    let mut normalized = std::collections::BTreeSet::new();
    for value in values {
        let value = value.trim();
        if !valid_id(value) || !normalized.insert(value.to_owned()) {
            return Err(ValidationError::InvalidBatchMeta);
        }
    }
    Ok(normalized)
}

/// Resolves the pinned LatestNews redirect IDs at the response-validation
/// boundary. SourceItems accepts these redirects even when batch selection
/// excludes a disabled canonical source.
fn canonical_source_id(value: &str) -> &str {
    latestnews_source_redirect(value).map_or(value, |(canonical_id, _)| canonical_id)
}

/// Batch redirects must point to a selectable source in the pinned LatestNews
/// catalog. The qqvideo redirect remains diagnosed as invalid because its
/// target source is disabled for batch selection.
fn canonical_batch_source_id(value: &str) -> &str {
    match latestnews_source_redirect(value) {
        Some((canonical_id, true)) => canonical_id,
        Some((_, false)) | None => value,
    }
}

fn latestnews_source_redirect(value: &str) -> Option<(&'static str, bool)> {
    // Identifier redirects from the pinned LatestNews source directory
    // (de296df70c427be159539793e03f533a9208a96a), not a source catalog copy.
    let (canonical_id, batch_selectable) = match value {
        "v2ex" => ("v2ex-share", true),
        "wallstreetcn" => ("wallstreetcn-quick", true),
        "36kr" => ("36kr-quick", true),
        "pcbeta" => ("pcbeta-windows11", true),
        "cls" => ("cls-telegraph", true),
        "xueqiu" => ("xueqiu-hotstock", true),
        "fastbull" => ("fastbull-express", true),
        "github" => ("github-trending-today", true),
        "bilibili" => ("bilibili-hot-search", true),
        "chongbuluo" => ("chongbuluo-latest", true),
        "tencent" => ("tencent-hot", true),
        "qqvideo" => ("qqvideo-cartoon", false),
        "iqiyi" => ("iqiyi-hot-ranklist", true),
        "youku" => ("youku-webcomic-today", true),
        "amz123" => ("amz123-kx", true),
        "epic" => ("epic-free-game", true),
        _ => return None,
    };
    Some((canonical_id, batch_selectable))
}

fn normalize_selector_echo(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .collect()
}

fn valid_filter_since(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(|value| {
        let Some(milliseconds) = value.as_u64() else {
            return false;
        };
        (1..=MAX_ARTICLE_MILLISECONDS).contains(&milliseconds)
    })
}

fn validate_item_filter_window(
    items: &[NewsItem],
    since: Option<&serde_json::Value>,
    limit: Option<usize>,
) -> bool {
    if limit.is_some_and(|limit| !(1..=100).contains(&limit) || items.len() > limit) {
        return false;
    }
    let Some(since) = since else {
        return true;
    };
    let Some(since_milliseconds) = since.as_u64() else {
        return false;
    };
    items.iter().all(|item| {
        let timestamp = item
            .pub_date
            .as_ref()
            .or_else(|| item.extra.as_ref().and_then(|extra| extra.get("date")));
        timestamp
            .and_then(normalize_history_since)
            .and_then(|value| value.as_u64())
            .is_some_and(|timestamp| timestamp >= since_milliseconds)
    })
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
        if item.name.trim().is_empty() || item.name.encode_utf16().count() > MAX_NAME_LENGTH {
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
        && trimmed.encode_utf16().count() <= MAX_ID_LENGTH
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
            let trimmed = value.trim();
            !trimmed.is_empty() && trimmed.encode_utf16().count() <= 128
        }
        serde_json::Value::Number(value) => value.as_f64().is_some_and(|value| value.is_finite()),
        _ => false,
    }
}

fn valid_extra(value: &serde_json::Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    valid_extra_text(object.get("hover"), 8_192)
        && valid_extra_date(object.get("date"))
        && valid_extra_info(object.get("info"))
        && valid_extra_number(object.get("diff"))
        && valid_extra_icon(object.get("icon"))
}

fn valid_extra_text(value: Option<&serde_json::Value>, max_length: usize) -> bool {
    value.is_none_or(|value| {
        value
            .as_str()
            .is_some_and(|text| text.encode_utf16().count() <= max_length)
    })
}

fn valid_extra_date(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(valid_wire_date)
}

fn valid_extra_info(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(|value| {
        value.as_bool() == Some(false)
            || value
                .as_str()
                .is_some_and(|text| text.encode_utf16().count() <= 1_024)
    })
}

fn valid_extra_number(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(|value| value.as_f64().is_some_and(f64::is_finite))
}

fn valid_extra_icon(value: Option<&serde_json::Value>) -> bool {
    let Some(value) = value else {
        return true;
    };
    if value.as_bool() == Some(false) {
        return true;
    }
    if let Some(text) = value.as_str() {
        let trimmed = text.trim();
        return !trimmed.is_empty() && trimmed.encode_utf16().count() <= MAX_URL_LENGTH;
    }
    let Some(object) = value.as_object() else {
        return false;
    };
    let Some(url) = object.get("url").and_then(serde_json::Value::as_str) else {
        return false;
    };
    let Some(scale) = object.get("scale").and_then(serde_json::Value::as_f64) else {
        return false;
    };
    let url = url.trim();
    !url.is_empty()
        && url.encode_utf16().count() <= MAX_URL_LENGTH
        && scale.is_finite()
        && (0.0..=10.0).contains(&scale)
}

fn valid_http_url(value: &str) -> bool {
    if value
        .chars()
        .any(|character| character.is_control() || character == '\\')
    {
        return false;
    }
    let trimmed = value.trim();
    let Some((scheme, remainder)) = trimmed.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https"))
        || remainder.is_empty()
        || trimmed.encode_utf16().count() > MAX_URL_LENGTH
        || remainder.chars().any(|character| {
            character.is_whitespace() || character.is_control() || character == '\\'
        })
    {
        return false;
    }
    let authority = remainder.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') {
        return false;
    }
    if authority.starts_with('[') {
        let Some(close) = authority.find(']') else {
            return false;
        };
        let suffix = &authority[close + 1..];
        if !suffix.is_empty() {
            let Some(port) = suffix.strip_prefix(':') else {
                return false;
            };
            if port.is_empty() || port.parse::<u16>().is_err() {
                return false;
            }
        }
    } else {
        if authority.matches(':').count() > 1 {
            return false;
        }
        if let Some((host, port)) = authority.rsplit_once(':')
            && (host.is_empty() || port.is_empty() || port.parse::<u16>().is_err())
        {
            return false;
        }
    }
    true
}
