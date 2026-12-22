//! Pure projection from crawler batches to the existing contract DTOs.
//!
//! The projection does not validate or rewrite article fields. The contract
//! validator remains the single boundary that checks IDs, titles, URLs, dates,
//! and `extra`. Parser diagnostics stay with the caller-owned `CrawlBatch` and
//! are not turned into fabricated API errors.

use serde_json::Value;
use siftivra_contract::{SourceItemsMeta, SourceItemsResponse, SourceResponse, SourceStatus};

use crate::{CrawlBatch, CrawlHealth, CrawlStatus};

/// The maximum number of items accepted by one contract source response.
///
/// The crawler parser can use a larger source-specific limit, but a projection
/// must not create a DTO that the existing contract rejects.
pub const MAX_PROJECTED_SOURCE_ITEMS: usize = 30;

/// Projection failures that protect the contract boundary without duplicating
/// its field validation rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectionError {
    EmptySourceId,
    SourceMismatch { item_index: usize },
    TooManyItems { actual: usize, max: usize },
}

impl std::fmt::Display for ProjectionError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptySourceId => formatter.write_str("crawler batch has an empty source id"),
            Self::SourceMismatch { item_index } => {
                write!(
                    formatter,
                    "crawler item {item_index} has a different source id"
                )
            }
            Self::TooManyItems { actual, max } => {
                write!(
                    formatter,
                    "crawler batch has {actual} items; maximum is {max}"
                )
            }
        }
    }
}

impl std::error::Error for ProjectionError {}

/// Projects one crawler batch into the existing source response shape.
///
/// `observed_at_millis` is used only for the response envelope's
/// `updatedTime`. An article without a source publication date remains
/// undated; the observation time is never copied into the article.
pub fn project_source_response(
    batch: &CrawlBatch,
    observed_at_millis: u64,
) -> Result<SourceResponse, ProjectionError> {
    validate_batch_shape(batch)?;
    Ok(SourceResponse {
        id: batch.source_id.clone(),
        status: source_status(batch),
        name: None,
        updated_time: Value::from(observed_at_millis),
        items: batch
            .items
            .iter()
            .map(|article| article.item.clone())
            .collect(),
    })
}

/// Projects one crawler batch into the source-items response shape.
///
/// The response intentionally has an empty `errors` array. Parser diagnostics
/// describe skipped or duplicate source rows, not transport or contract
/// failures; callers that need them must retain `CrawlBatch::diagnostics`.
pub fn project_source_items_response(
    batch: &CrawlBatch,
    observed_at_millis: u64,
) -> Result<SourceItemsResponse, ProjectionError> {
    let data = project_source_response(batch, observed_at_millis)?;
    let item_count = data.items.len();
    Ok(SourceItemsResponse {
        meta: SourceItemsMeta {
            generated_at: observed_at_millis as f64,
            source_id: data.id.clone(),
            status: data.status,
            item_count,
            // The parser batch does not expose a raw input count. Do not
            // fabricate one from diagnostics; equal counts remain valid.
            unfiltered_item_count: item_count,
            since: None,
            limit: None,
        },
        data,
        errors: Vec::new(),
    })
}

/// Projects several independent batches while preserving caller order and
/// source identity. Each batch is validated independently before any DTO is
/// returned, so one bad source cannot be silently merged into another.
pub fn project_source_responses(
    batches: &[CrawlBatch],
    observed_at_millis: u64,
) -> Result<Vec<SourceResponse>, ProjectionError> {
    batches
        .iter()
        .map(|batch| project_source_response(batch, observed_at_millis))
        .collect()
}

fn validate_batch_shape(batch: &CrawlBatch) -> Result<(), ProjectionError> {
    if batch.source_id.trim().is_empty() {
        return Err(ProjectionError::EmptySourceId);
    }
    if batch.items.len() > MAX_PROJECTED_SOURCE_ITEMS {
        return Err(ProjectionError::TooManyItems {
            actual: batch.items.len(),
            max: MAX_PROJECTED_SOURCE_ITEMS,
        });
    }
    for (item_index, article) in batch.items.iter().enumerate() {
        if article.source_id != batch.source_id {
            return Err(ProjectionError::SourceMismatch { item_index });
        }
    }
    Ok(())
}

fn source_status(batch: &CrawlBatch) -> SourceStatus {
    match batch.status {
        CrawlStatus::Empty => SourceStatus::Empty,
        CrawlStatus::Complete => match batch.health {
            CrawlHealth::Healthy | CrawlHealth::HealthyWithDiagnostics => SourceStatus::Success,
            CrawlHealth::Empty => SourceStatus::Empty,
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use siftivra_contract::{NewsItem, ValidationError};

    use super::*;
    use crate::{CrawlDiagnostic, CrawlHealth, CrawlStatus, CrawledArticle, FeedFormat};

    fn article(source_id: &str, id: &str, title: &str, url: &str) -> CrawledArticle {
        CrawledArticle {
            source_id: source_id.to_owned(),
            item: NewsItem {
                id: Value::String(id.to_owned()),
                title: title.to_owned(),
                url: url.to_owned(),
                mobile_url: None,
                pub_date: None,
                extra: None,
            },
            canonical_key: url.to_owned(),
            summary: None,
            author: None,
            descendants: None,
        }
    }

    fn batch(source_id: &str, items: Vec<CrawledArticle>) -> CrawlBatch {
        CrawlBatch {
            source_id: source_id.to_owned(),
            format: FeedFormat::Rss2,
            parser_version: "rss-atom-v1",
            status: if items.is_empty() {
                CrawlStatus::Empty
            } else {
                CrawlStatus::Complete
            },
            health: if items.is_empty() {
                CrawlHealth::Empty
            } else {
                CrawlHealth::Healthy
            },
            items,
            diagnostics: Vec::new(),
        }
    }

    #[test]
    fn projects_complete_items_without_fabricating_article_dates() {
        let batch = batch(
            "rust-blog",
            vec![article(
                "rust-blog",
                "post-1",
                "A title",
                "https://blog.example/post-1",
            )],
        );
        let response =
            project_source_response(&batch, 1_700_000_000_000).expect("valid batch projects");
        assert_eq!(response.id, "rust-blog");
        assert_eq!(response.status, SourceStatus::Success);
        assert_eq!(response.updated_time, json!(1_700_000_000_000u64));
        assert_eq!(response.items[0].pub_date, None);
        response.validate().expect("projected response validates");
    }

    #[test]
    fn projects_empty_and_diagnostic_batches_without_errors() {
        let empty = batch("empty", Vec::new());
        let response = project_source_items_response(&empty, 100).expect("empty projects");
        assert_eq!(response.data.status, SourceStatus::Empty);
        assert_eq!(response.data.items.len(), 0);
        assert_eq!(response.meta.item_count, 0);
        assert_eq!(response.meta.unfiltered_item_count, 0);
        assert!(response.errors.is_empty());
        response.validate().expect("empty response validates");

        let mut diagnostic = batch(
            "hackernews",
            vec![article(
                "hackernews",
                "42",
                "Story",
                "https://example.com/story",
            )],
        );
        diagnostic.health = CrawlHealth::HealthyWithDiagnostics;
        diagnostic.diagnostics.push(CrawlDiagnostic::Skipped {
            item_index: 1,
            reason: "comment item",
        });
        let projected =
            project_source_items_response(&diagnostic, 101).expect("diagnostic projects");
        assert_eq!(projected.data.status, SourceStatus::Success);
        assert!(projected.errors.is_empty());
        assert_eq!(diagnostic.diagnostics.len(), 1);
    }

    #[test]
    fn preserves_multiple_source_order_and_isolation() {
        let batches = vec![
            batch(
                "rss",
                vec![article("rss", "rss-1", "RSS", "https://example.com/rss")],
            ),
            batch(
                "hackernews",
                vec![article(
                    "hackernews",
                    "hn-1",
                    "HN",
                    "https://example.com/hn",
                )],
            ),
        ];
        let projected = project_source_responses(&batches, 200).expect("sources project");
        assert_eq!(
            projected
                .iter()
                .map(|source| source.id.as_str())
                .collect::<Vec<_>>(),
            ["rss", "hackernews"]
        );
        assert_eq!(projected[0].items[0].id, json!("rss-1"));
        assert_eq!(projected[1].items[0].id, json!("hn-1"));
    }

    #[test]
    fn rejects_mismatched_source_and_contract_over_limit() {
        let mut mismatched = batch(
            "rss",
            vec![article(
                "hackernews",
                "1",
                "Wrong source",
                "https://example.com/wrong",
            )],
        );
        assert_eq!(
            project_source_response(&mismatched, 1),
            Err(ProjectionError::SourceMismatch { item_index: 0 })
        );

        mismatched.items.clear();
        mismatched.source_id.clear();
        assert_eq!(
            project_source_response(&mismatched, 1),
            Err(ProjectionError::EmptySourceId)
        );

        let items = (0..=MAX_PROJECTED_SOURCE_ITEMS)
            .map(|index| {
                article(
                    "rss",
                    &index.to_string(),
                    "Title",
                    "https://example.com/item",
                )
            })
            .collect();
        let over_limit = batch("rss", items);
        assert_eq!(
            project_source_response(&over_limit, 1),
            Err(ProjectionError::TooManyItems {
                actual: MAX_PROJECTED_SOURCE_ITEMS + 1,
                max: MAX_PROJECTED_SOURCE_ITEMS,
            })
        );
    }

    #[test]
    fn contract_validation_remains_the_url_and_field_boundary() {
        let batch = batch(
            "rss",
            vec![article("rss", "1", "Title", "javascript:alert(1)")],
        );
        let projected = project_source_response(&batch, 1).expect("shape projects");
        assert_eq!(projected.validate(), Err(ValidationError::InvalidItemUrl));
    }
}
