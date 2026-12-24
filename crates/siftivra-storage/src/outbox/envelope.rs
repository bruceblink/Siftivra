use super::*;
use serde::{Deserialize, Serialize};
use uuid::{Uuid, Variant};

#[derive(Deserialize, Serialize)]
pub(super) struct ReadingEnvelope {
    pub(super) schema_version: i64,
    pub(super) origin_id: Uuid,
    pub(super) pairing_epoch: i64,
    pub(super) operation_id: Uuid,
    pub(super) revision: i64,
    pub(super) node_scope: String,
    pub(super) api_scope: String,
    pub(super) account_scope: String,
    pub(super) profile: String,
    pub(super) query_fingerprint: String,
    pub(super) article_key: String,
    pub(super) status: String,
    pub(super) updated_at_ms: i64,
}

pub(super) fn parse_pairing(origin_id: &str, pairing_epoch: i64) -> Result<Pairing, StorageError> {
    let origin_id = Uuid::parse_str(origin_id).map_err(|_| StorageError::OutboxPairMismatch)?;
    if !is_uuid_v4(origin_id) || pairing_epoch <= 0 {
        return Err(StorageError::OutboxPairMismatch);
    }
    Ok(Pairing {
        origin_id,
        pairing_epoch,
    })
}

pub(super) fn new_uuid_v4() -> Result<Uuid, StorageError> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| StorageError::OutboxRandomSource)?;
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    Ok(Uuid::from_bytes(bytes))
}

pub(super) fn validate_admission(
    scope: &StorageScope,
    article_key: &str,
    updated_at_ms: i64,
    operation_id: Uuid,
) -> Result<(), StorageError> {
    if !scope.valid() {
        return Err(StorageError::InvalidScope);
    }
    if !valid_text(article_key, MAX_ARTICLE_KEY_LENGTH) {
        return Err(StorageError::InvalidArticleKey);
    }
    if updated_at_ms < 0 {
        return Err(StorageError::InvalidTimestamp);
    }
    if !is_uuid_v4(operation_id) {
        return Err(StorageError::OutboxInvalidOperation);
    }
    Ok(())
}

pub(super) fn encode_envelope(
    pairing: &Pairing,
    operation_id: Uuid,
    revision: i64,
    scope: &StorageScope,
    article_key: &str,
    status: ReadingStatus,
    updated_at_ms: i64,
) -> Result<Vec<u8>, StorageError> {
    let envelope = ReadingEnvelope {
        schema_version: OUTBOX_SCHEMA_VERSION,
        origin_id: pairing.origin_id,
        pairing_epoch: pairing.pairing_epoch,
        operation_id,
        revision,
        node_scope: scope.node_scope.clone(),
        api_scope: scope.api_scope.clone(),
        account_scope: scope.account_scope.clone(),
        profile: scope.profile.clone(),
        query_fingerprint: scope.query_fingerprint.clone(),
        article_key: article_key.to_owned(),
        status: status.as_stored().unwrap_or("unread").to_owned(),
        updated_at_ms,
    };
    serde_json::to_vec(&envelope).map_err(|_| StorageError::OutboxInvalidOperation)
}

pub(super) fn decode_operation(envelope: &[u8]) -> Result<ReadingOutboxOperation, StorageError> {
    if envelope.len() > MAX_ENVELOPE_BYTES {
        return Err(StorageError::OutboxInvalidOperation);
    }
    let decoded: ReadingEnvelope =
        serde_json::from_slice(envelope).map_err(|_| StorageError::OutboxInvalidOperation)?;
    if decoded.schema_version != OUTBOX_SCHEMA_VERSION
        || !is_uuid_v4(decoded.origin_id)
        || decoded.pairing_epoch <= 0
        || decoded.revision <= 0
        || decoded.updated_at_ms < 0
        || !valid_text(&decoded.article_key, MAX_ARTICLE_KEY_LENGTH)
    {
        return Err(StorageError::OutboxInvalidOperation);
    }
    let scope = StorageScope::new(
        decoded.node_scope,
        decoded.api_scope,
        decoded.account_scope,
        decoded.profile,
        decoded.query_fingerprint,
    )?;
    let status = ReadingStatus::from_stored(&decoded.status)
        .or_else(|| (decoded.status == "unread").then_some(ReadingStatus::Unread))
        .ok_or(StorageError::OutboxInvalidOperation)?;
    Ok(ReadingOutboxOperation {
        origin_id: decoded.origin_id,
        pairing_epoch: decoded.pairing_epoch,
        operation_id: decoded.operation_id,
        revision: decoded.revision,
        scope,
        article_key: decoded.article_key,
        status,
        updated_at_ms: decoded.updated_at_ms,
        envelope: envelope.to_vec(),
    })
}

fn is_uuid_v4(value: Uuid) -> bool {
    value.get_version_num() == 4 && value.get_variant() == Variant::RFC4122
}

pub(super) fn validate_operation(operation: &ReadingOutboxOperation) -> Result<(), StorageError> {
    validate_admission(
        &operation.scope,
        &operation.article_key,
        operation.updated_at_ms,
        operation.operation_id,
    )?;
    let decoded = decode_operation(&operation.envelope)?;
    if decoded != *operation {
        return Err(StorageError::OutboxInvalidOperation);
    }
    Ok(())
}
