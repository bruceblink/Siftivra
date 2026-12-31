//! Local RSS/Atom observations, without a remote node, envelope or API client.
use super::{read_document, required_text};
use crate::{CrawlError, CrawlLimits};
use siftivra_core::vnext::{
    CanonicalArticleUrl,
    feed::{ArticleObservation, RemoteIdKind},
};
use time::{
    OffsetDateTime,
    format_description::well_known::{Rfc2822, Rfc3339},
};

/// Parse one complete source snapshot. Never publish a prefix of a failed read.
/// The publisher's item identifier is provenance, not a reading-state key.
pub fn parse_local_feed(
    source_id: &str,
    input: &[u8],
) -> Result<Vec<ArticleObservation>, CrawlError> {
    if source_id.trim() != source_id {
        return Err(CrawlError::InvalidSourceId);
    }
    let limits = CrawlLimits::default();
    let mut rows = Vec::new();
    read_document(source_id, input, limits, |fields, index| {
        let original_url = required_text(fields.url, index, "url", &limits)?;
        let canonical_url = CanonicalArticleUrl::parse(&original_url)
            .map_err(|_| CrawlError::InvalidUrl { item_index: index })?;
        let title = required_text(fields.title, index, "title", &limits)?;
        let remote_id = required_text(fields.id, index, "id", &limits)?;
        rows.push(ArticleObservation {
            source_id: source_id.to_owned(),
            remote_id,
            remote_id_kind: RemoteIdKind::Text,
            original_url,
            canonical_url,
            title,
            published_at_ms: fields.date.as_deref().and_then(publication_time),
            observed_at_ms: None,
        });
        Ok(())
    })?;
    Ok(rows)
}

fn publication_time(raw: &str) -> Option<u64> {
    let date = OffsetDateTime::parse(raw.trim(), &Rfc3339)
        .or_else(|_| OffsetDateTime::parse(raw.trim(), &Rfc2822))
        .ok()?;
    u64::try_from(date.unix_timestamp_nanos() / 1_000_000).ok()
}
