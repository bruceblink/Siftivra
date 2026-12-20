use crate::history::MAX_ARTICLE_MILLISECONDS;
use crate::history_since::normalize_history_since;

use super::types::*;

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
            || !valid_filter_since(self.meta.since.as_ref())
            || !validate_item_filter_window(
                &self.data.items,
                self.meta.since.as_ref(),
                self.meta.limit,
            )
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
            || !valid_filter_since(self.meta.filters.since.as_ref())
            || !self.data.iter().all(|source| {
                validate_item_filter_window(
                    &source.items,
                    self.meta.filters.since.as_ref(),
                    self.meta.filters.limit,
                )
            })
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

fn valid_filter_since(value: Option<&serde_json::Value>) -> bool {
    value.is_none_or(|value| {
        let Some(milliseconds) = value.as_u64() else {
            return false;
        };
        (1..=MAX_ARTICLE_MILLISECONDS).contains(&milliseconds)
            && normalize_history_since(value).and_then(|normalized| normalized.as_u64())
                == Some(milliseconds)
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
    let Some(since_milliseconds) = normalize_history_since(since).and_then(|value| value.as_u64())
    else {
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
