//! Versioned JSON export and import for the S2 storage foundation.
//!
//! The format is intentionally small and explicit. It is validated before any
//! database mutation, then imported with one SQLite transaction.

use std::collections::BTreeSet;

use rusqlite::params;
use serde::{Deserialize, Deserializer, Serialize};

use super::{
    HistorySearchScope, HistorySearchScopeInput, MAX_ARTICLE_KEY_LENGTH, MAX_CACHE_PAYLOAD_BYTES,
    MAX_HISTORY_PAYLOAD_BYTES, MAX_HISTORY_SNAPSHOTS, MAX_SCOPE_LENGTH, Storage, StorageError,
    StorageScope, valid_text,
};

pub(crate) const EXPORT_VERSION: u32 = 2;
const LEGACY_EXPORT_VERSION: u32 = 1;
const MAX_EXPORT_RECORDS: usize = 100_000;
const MAX_EXPORT_BYTES: usize = MAX_EXPORT_RECORDS * 1024;

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportEnvelope {
    version: u32,
    cache_snapshots: Vec<ExportCacheSnapshot>,
    reading_states: Vec<ExportReadingState>,
    #[serde(default, deserialize_with = "deserialize_history_search_snapshots")]
    history_search_snapshots: Option<Vec<ExportHistorySearchSnapshot>>,
}

fn deserialize_history_search_snapshots<'de, D>(
    deserializer: D,
) -> Result<Option<Vec<ExportHistorySearchSnapshot>>, D::Error>
where
    D: Deserializer<'de>,
{
    Vec::<ExportHistorySearchSnapshot>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportCacheSnapshot {
    node_scope: String,
    api_scope: String,
    account_scope: String,
    query_fingerprint: String,
    fetched_at_ms: i64,
    payload: Vec<u8>,
    complete: bool,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportReadingState {
    node_scope: String,
    account_scope: String,
    profile: String,
    article_key: String,
    status: String,
    updated_at_ms: i64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ExportHistorySearchSnapshot {
    node_scope: String,
    api_scope: String,
    account_scope: String,
    profile: String,
    query: String,
    source_key: String,
    since_key: String,
    limit: u32,
    fetched_at_ms: i64,
    payload: Vec<u8>,
    complete: bool,
}

pub(crate) fn export_snapshot(storage: &Storage) -> Result<Vec<u8>, StorageError> {
    let mut cache_snapshots = Vec::new();
    let mut statement = storage.connection.prepare(
        "SELECT node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete \
         FROM cache_snapshot ORDER BY node_scope, api_scope, account_scope, query_fingerprint \
         LIMIT ?1",
    )?;
    let limit = i64::try_from(MAX_EXPORT_RECORDS + 1).expect("export record bound fits SQLite");
    let rows = statement.query_map([limit], |row| {
        Ok(ExportCacheSnapshot {
            node_scope: row.get(0)?,
            api_scope: row.get(1)?,
            account_scope: row.get(2)?,
            query_fingerprint: row.get(3)?,
            fetched_at_ms: row.get(4)?,
            payload: row.get(5)?,
            complete: row.get::<_, i64>(6)? != 0,
        })
    })?;
    for row in rows {
        cache_snapshots.push(row?);
    }

    let mut reading_states = Vec::new();
    let mut statement = storage.connection.prepare(
        "SELECT node_scope, account_scope, profile, article_key, status, updated_at_ms \
         FROM reading_state ORDER BY node_scope, account_scope, profile, article_key \
         LIMIT ?1",
    )?;
    let rows = statement.query_map([limit], |row| {
        Ok(ExportReadingState {
            node_scope: row.get(0)?,
            account_scope: row.get(1)?,
            profile: row.get(2)?,
            article_key: row.get(3)?,
            status: row.get(4)?,
            updated_at_ms: row.get(5)?,
        })
    })?;
    for row in rows {
        reading_states.push(row?);
    }

    if cache_snapshots.len() > MAX_EXPORT_RECORDS || reading_states.len() > MAX_EXPORT_RECORDS {
        return Err(StorageError::ExportTooLarge);
    }
    let mut history_search_snapshots = Vec::new();
    let mut statement = storage.connection.prepare(
        "SELECT node_scope, api_scope, account_scope, profile, query, source_key, since_key, page_limit, fetched_at_ms, payload, complete \
         FROM history_search_snapshot ORDER BY node_scope, api_scope, account_scope, profile, query, source_key, since_key, page_limit \
         LIMIT ?1",
    )?;
    let rows = statement.query_map([limit], |row| {
        Ok(ExportHistorySearchSnapshot {
            node_scope: row.get(0)?,
            api_scope: row.get(1)?,
            account_scope: row.get(2)?,
            profile: row.get(3)?,
            query: row.get(4)?,
            source_key: row.get(5)?,
            since_key: row.get(6)?,
            limit: row.get(7)?,
            fetched_at_ms: row.get(8)?,
            payload: row.get(9)?,
            complete: row.get::<_, i64>(10)? != 0,
        })
    })?;
    for row in rows {
        history_search_snapshots.push(row?);
    }
    if history_search_snapshots.len() > MAX_HISTORY_SNAPSHOTS {
        return Err(StorageError::ExportTooLarge);
    }
    let envelope = ExportEnvelope {
        version: EXPORT_VERSION,
        cache_snapshots,
        reading_states,
        history_search_snapshots: Some(history_search_snapshots),
    };
    validate_envelope(&envelope)?;
    let bytes = serde_json::to_vec(&envelope).map_err(|_| StorageError::ExportDecode)?;
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(StorageError::ExportTooLarge);
    }
    Ok(bytes)
}

pub(crate) fn import_snapshot(storage: &mut Storage, bytes: &[u8]) -> Result<(), StorageError> {
    if bytes.len() > MAX_EXPORT_BYTES {
        return Err(StorageError::ExportTooLarge);
    }
    let envelope: ExportEnvelope =
        serde_json::from_slice(bytes).map_err(|_| StorageError::ExportDecode)?;
    validate_envelope(&envelope)?;

    storage.write_transaction(|transaction| {
        transaction.execute("DELETE FROM cache_snapshot", [])?;
        transaction.execute("DELETE FROM reading_state", [])?;
        transaction.execute("DELETE FROM history_search_snapshot", [])?;
        for cache in &envelope.cache_snapshots {
            transaction.execute(
                "INSERT INTO cache_snapshot (node_scope, api_scope, account_scope, query_fingerprint, fetched_at_ms, payload, complete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    cache.node_scope,
                    cache.api_scope,
                    cache.account_scope,
                    cache.query_fingerprint,
                    cache.fetched_at_ms,
                    cache.payload,
                    i64::from(cache.complete),
                ],
            )?;
        }
        for reading in &envelope.reading_states {
            transaction.execute(
                "INSERT INTO reading_state (node_scope, account_scope, profile, article_key, status, updated_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    reading.node_scope,
                    reading.account_scope,
                    reading.profile,
                    reading.article_key,
                    reading.status,
                    reading.updated_at_ms,
                ],
            )?;
        }
        for history in envelope
            .history_search_snapshots
            .as_deref()
            .unwrap_or_default()
        {
            transaction.execute(
                "INSERT INTO history_search_snapshot (node_scope, api_scope, account_scope, profile, query, source_key, since_key, page_limit, fetched_at_ms, payload, complete) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                params![
                    history.node_scope,
                    history.api_scope,
                    history.account_scope,
                    history.profile,
                    history.query,
                    history.source_key,
                    history.since_key,
                    i64::from(history.limit),
                    history.fetched_at_ms,
                    history.payload,
                    i64::from(history.complete),
                ],
            )?;
        }
        Ok(())
    })
}

fn validate_envelope(envelope: &ExportEnvelope) -> Result<(), StorageError> {
    if envelope.version != EXPORT_VERSION && envelope.version != LEGACY_EXPORT_VERSION {
        return Err(StorageError::ExportUnsupportedVersion {
            version: envelope.version,
        });
    }
    if envelope.version == LEGACY_EXPORT_VERSION && envelope.history_search_snapshots.is_some() {
        return Err(StorageError::ExportInvalid);
    }
    if envelope.version == EXPORT_VERSION && envelope.history_search_snapshots.is_none() {
        return Err(StorageError::ExportInvalid);
    }
    let history_search_snapshots = envelope
        .history_search_snapshots
        .as_deref()
        .unwrap_or_default();
    if envelope.cache_snapshots.len() > MAX_EXPORT_RECORDS
        || envelope.reading_states.len() > MAX_EXPORT_RECORDS
        || history_search_snapshots.len() > MAX_HISTORY_SNAPSHOTS
    {
        return Err(StorageError::ExportTooLarge);
    }

    let mut cache_keys = BTreeSet::new();
    for cache in &envelope.cache_snapshots {
        let scope = StorageScope::new(
            cache.node_scope.clone(),
            cache.api_scope.clone(),
            cache.account_scope.clone(),
            "export",
            cache.query_fingerprint.clone(),
        )
        .map_err(|_| StorageError::ExportInvalid)?;
        if !scope.valid()
            || cache.fetched_at_ms < 0
            || cache.payload.len() > MAX_CACHE_PAYLOAD_BYTES
            || !cache_keys.insert((
                cache.node_scope.as_str(),
                cache.api_scope.as_str(),
                cache.account_scope.as_str(),
                cache.query_fingerprint.as_str(),
            ))
        {
            return Err(StorageError::ExportInvalid);
        }
    }

    let mut reading_keys = BTreeSet::new();
    for reading in &envelope.reading_states {
        if !valid_text(&reading.node_scope, MAX_SCOPE_LENGTH)
            || !valid_text(&reading.account_scope, MAX_SCOPE_LENGTH)
            || !valid_text(&reading.profile, MAX_SCOPE_LENGTH)
            || !valid_text(&reading.article_key, MAX_ARTICLE_KEY_LENGTH)
            || reading.updated_at_ms < 0
            || !matches!(reading.status.as_str(), "read" | "saved" | "hidden")
            || !reading_keys.insert((
                reading.node_scope.as_str(),
                reading.account_scope.as_str(),
                reading.profile.as_str(),
                reading.article_key.as_str(),
            ))
        {
            return Err(StorageError::ExportInvalid);
        }
    }
    let mut history_keys = BTreeSet::new();
    for history in history_search_snapshots {
        let source_key = (!history.source_key.is_empty()).then(|| history.source_key.clone());
        let since_key = (!history.since_key.is_empty()).then(|| history.since_key.clone());
        let mut input = HistorySearchScopeInput::new(
            history.node_scope.clone(),
            history.api_scope.clone(),
            history.account_scope.clone(),
            history.profile.clone(),
            history.query.clone(),
            history.limit,
        );
        if let Some(source_key) = source_key {
            input = input.with_source_key(source_key);
        }
        if let Some(since_key) = since_key {
            input = input.with_since_key(since_key);
        }
        let scope = HistorySearchScope::new(input).map_err(|_| StorageError::ExportInvalid)?;
        if history.fetched_at_ms < 0
            || history.payload.len() > MAX_HISTORY_PAYLOAD_BYTES
            || !history_keys.insert((
                history.node_scope.as_str(),
                history.api_scope.as_str(),
                history.account_scope.as_str(),
                history.profile.as_str(),
                history.query.as_str(),
                history.source_key.as_str(),
                history.since_key.as_str(),
                history.limit,
            ))
            || scope.query() != history.query
        {
            return Err(StorageError::ExportInvalid);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
