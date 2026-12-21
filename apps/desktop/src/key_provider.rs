//! Bounded storage-key providers for the explicit desktop persistence path.
//!
//! The provider is called from a background worker.  It never returns a
//! plaintext fallback when the platform secure store is unavailable.

use std::fmt;
#[cfg(test)]
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use siftivra_storage::{STORAGE_KEY_BYTES, StorageKey};

const KEYCHAIN_SERVICE: &str = "com.bruceblink.siftivra.storage";

#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum KeyProviderError {
    #[cfg(not(target_os = "macos"))]
    EncryptionUnavailable,
    InvalidSecretLength { expected: usize, actual: usize },
    RandomSource,
    SecureStore,
}

impl fmt::Display for KeyProviderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(not(target_os = "macos"))]
            Self::EncryptionUnavailable => formatter.write_str("encryption unavailable"),
            Self::InvalidSecretLength { expected, actual } => {
                write!(formatter, "invalid storage key length: expected {expected}, got {actual}")
            }
            Self::RandomSource => formatter.write_str("secure random source unavailable"),
            Self::SecureStore => formatter.write_str("secure storage unavailable"),
        }
    }
}

pub(crate) trait StorageKeyProvider: Send + Sync {
    fn get_or_create(
        &self,
        profile: &str,
        account_scope: &str,
    ) -> Result<StorageKey, KeyProviderError>;
}

#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct MemoryKeyProvider {
    secrets: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
}

#[cfg(test)]
impl MemoryKeyProvider {
    pub(crate) fn with_secret(secret: &[u8]) -> Self {
        let provider = Self::default();
        provider
            .secrets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert("default:default".to_owned(), secret.to_vec());
        provider
    }
}

#[cfg(test)]
impl StorageKeyProvider for MemoryKeyProvider {
    fn get_or_create(
        &self,
        profile: &str,
        account_scope: &str,
    ) -> Result<StorageKey, KeyProviderError> {
        let identity = key_identity(profile, account_scope);
        let mut secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        let secret = secrets
            .entry(identity)
            .or_insert_with(|| deterministic_test_secret(profile, account_scope));
        StorageKey::from_bytes(secret).map_err(|error| match error {
            siftivra_storage::StorageError::InvalidEncryptionKeyLength { expected, actual } => {
                KeyProviderError::InvalidSecretLength { expected, actual }
            }
            _ => KeyProviderError::SecureStore,
        })
    }
}

#[cfg(test)]
fn deterministic_test_secret(profile: &str, account_scope: &str) -> Vec<u8> {
    let mut secret = [0xA5; STORAGE_KEY_BYTES];
    for (index, byte) in profile
        .bytes()
        .chain(account_scope.bytes())
        .enumerate()
    {
        secret[index % STORAGE_KEY_BYTES] ^= byte;
    }
    secret.to_vec()
}

#[derive(Debug, Default, Clone)]
pub(crate) struct PlatformKeyProvider {
    key: Arc<Mutex<Option<StorageKey>>>,
}

#[cfg(target_os = "macos")]
impl StorageKeyProvider for PlatformKeyProvider {
    fn get_or_create(
        &self,
        profile: &str,
        account_scope: &str,
    ) -> Result<StorageKey, KeyProviderError> {
        let mut cached = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = cached.as_ref() {
            return Ok(key.clone());
        }
        let account = key_identity(profile, account_scope);
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &account)
            .map_err(|_| KeyProviderError::SecureStore)?;
        let key = match entry.get_secret() {
            Ok(secret) => StorageKey::from_bytes(&secret).map_err(|error| match error {
                siftivra_storage::StorageError::InvalidEncryptionKeyLength { expected, actual } => {
                    KeyProviderError::InvalidSecretLength { expected, actual }
                }
                _ => KeyProviderError::SecureStore,
            }),
            Err(keyring::Error::NoEntry) => {
                let mut secret = [0u8; STORAGE_KEY_BYTES];
                getrandom::fill(&mut secret).map_err(|_| KeyProviderError::RandomSource)?;
                entry
                    .set_secret(&secret)
                    .map_err(|_| KeyProviderError::SecureStore)?;
                StorageKey::from_bytes(&secret).map_err(|_| KeyProviderError::SecureStore)
            }
            Err(_) => Err(KeyProviderError::SecureStore),
        }?;
        *cached = Some(key.clone());
        Ok(key)
    }
}

#[cfg(not(target_os = "macos"))]
impl StorageKeyProvider for PlatformKeyProvider {
    fn get_or_create(
        &self,
        _profile: &str,
        _account_scope: &str,
    ) -> Result<StorageKey, KeyProviderError> {
        Err(KeyProviderError::EncryptionUnavailable)
    }
}

fn key_identity(profile: &str, account_scope: &str) -> String {
    format!("{profile}:{account_scope}")
}

#[cfg(test)]
mod tests {
    use super::{KeyProviderError, MemoryKeyProvider, StorageKeyProvider};
    use siftivra_storage::STORAGE_KEY_BYTES;

    #[test]
    fn memory_provider_reuses_key_per_scope() {
        let provider = MemoryKeyProvider::default();
        let first = provider.get_or_create("profile", "account").unwrap();
        let second = provider.get_or_create("profile", "account").unwrap();
        let other = provider.get_or_create("profile", "other").unwrap();
        assert_eq!(first, second);
        assert_ne!(first, other);
    }

    #[test]
    fn memory_provider_rejects_invalid_existing_secret_without_fallback() {
        let provider = MemoryKeyProvider::with_secret(&[0x11; STORAGE_KEY_BYTES - 1]);
        assert!(matches!(
            provider.get_or_create("default", "default"),
            Err(KeyProviderError::InvalidSecretLength { .. })
        ));
    }

    #[test]
    fn memory_provider_never_exposes_secret_in_error_text() {
        let provider = MemoryKeyProvider::with_secret(&[0x22; STORAGE_KEY_BYTES - 1]);
        let error = provider.get_or_create("default", "default").unwrap_err();
        assert!(!error.to_string().contains("22"));
    }
}
