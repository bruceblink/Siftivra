//! Bounded storage-key providers for the explicit desktop persistence path.
//!
//! The provider is called from a background worker.  It never returns a
//! plaintext fallback when the platform secure store is unavailable.

#[cfg(test)]
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use siftivra_storage::{STORAGE_KEY_BYTES, StorageKey};

const KEYCHAIN_SERVICE: &str = "com.bruceblink.siftivra.storage";

#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum KeyProviderError {
    #[cfg(not(target_os = "macos"))]
    EncryptionUnavailable,
    InvalidSecretLength {
        expected: usize,
        actual: usize,
    },
    RandomSource,
    SecureStore,
}

impl fmt::Display for KeyProviderError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            #[cfg(not(target_os = "macos"))]
            Self::EncryptionUnavailable => formatter.write_str("encryption unavailable"),
            Self::InvalidSecretLength { expected, actual } => {
                write!(
                    formatter,
                    "invalid storage key length: expected {expected}, got {actual}"
                )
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

    /// Drops the in-process key handle without deleting the secure-store entry.
    /// Callers must quiesce workers before clearing a provider that they share.
    fn clear_cached_key(&self);
}

#[cfg(test)]
#[derive(Clone, Default)]
pub(crate) struct MemoryKeyProvider {
    secrets: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    cached: Arc<Mutex<Option<CachedKey>>>,
}

#[cfg(test)]
impl MemoryKeyProvider {
    pub(crate) fn with_secret(secret: &[u8]) -> Self {
        let provider = Self::default();
        provider
            .secrets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(legacy_key_identity("default", "default"), secret.to_vec());
        provider
    }

    #[cfg(test)]
    fn replace_secret_for_test(&self, secret: &[u8]) {
        self.secrets
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(legacy_key_identity("default", "default"), secret.to_vec());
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
        if let Some(key) = cached_key_for_identity(
            self.cached
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .as_ref(),
            &identity,
        ) {
            return Ok(key);
        }
        let mut secrets = self.secrets.lock().unwrap_or_else(PoisonError::into_inner);
        let secret = if let Some(secret) = secrets.get(&identity) {
            secret.clone()
        } else if let Some(secret) = secrets.get(&legacy_key_identity(profile, account_scope)) {
            secret.clone()
        } else {
            let secret = deterministic_test_secret(profile, account_scope);
            secrets.insert(identity.clone(), secret.clone());
            secret
        };
        let key = StorageKey::from_bytes(&secret).map_err(|error| match error {
            siftivra_storage::StorageError::InvalidEncryptionKeyLength { expected, actual } => {
                KeyProviderError::InvalidSecretLength { expected, actual }
            }
            _ => KeyProviderError::SecureStore,
        })?;
        *self.cached.lock().unwrap_or_else(PoisonError::into_inner) = Some(CachedKey {
            identity,
            key: key.clone(),
        });
        Ok(key)
    }

    fn clear_cached_key(&self) {
        *self.cached.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[cfg(test)]
fn deterministic_test_secret(profile: &str, account_scope: &str) -> Vec<u8> {
    let mut secret = [0xA5; STORAGE_KEY_BYTES];
    for (index, byte) in profile.bytes().chain(account_scope.bytes()).enumerate() {
        secret[index % STORAGE_KEY_BYTES] ^= byte;
    }
    secret.to_vec()
}

#[derive(Debug, Default, Clone)]
pub(crate) struct PlatformKeyProvider {
    key: Arc<Mutex<Option<CachedKey>>>,
}

/// Associates an in-process key cache entry with the profile/account identity
/// that selected it. Replacing the entry drops the old `StorageKey`, which
/// zeroizes its bytes.
#[derive(Debug, Clone)]
struct CachedKey {
    identity: String,
    key: StorageKey,
}

fn cached_key_for_identity(cached: Option<&CachedKey>, identity: &str) -> Option<StorageKey> {
    cached
        .filter(|entry| entry.identity == identity)
        .map(|entry| entry.key.clone())
}

#[cfg(target_os = "macos")]
fn decode_keychain_secret(secret: &[u8]) -> Result<StorageKey, KeyProviderError> {
    StorageKey::from_bytes(secret).map_err(|error| match error {
        siftivra_storage::StorageError::InvalidEncryptionKeyLength { expected, actual } => {
            KeyProviderError::InvalidSecretLength { expected, actual }
        }
        _ => KeyProviderError::SecureStore,
    })
}

#[cfg(target_os = "macos")]
fn read_keychain_key(entry: &keyring::Entry) -> Result<Option<StorageKey>, KeyProviderError> {
    match entry.get_secret() {
        Ok(secret) => decode_keychain_secret(&secret).map(Some),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(KeyProviderError::SecureStore),
    }
}

#[cfg(target_os = "macos")]
fn create_keychain_key(entry: &keyring::Entry) -> Result<StorageKey, KeyProviderError> {
    let mut secret = [0u8; STORAGE_KEY_BYTES];
    getrandom::fill(&mut secret).map_err(|_| KeyProviderError::RandomSource)?;
    entry
        .set_secret(&secret)
        .map_err(|_| KeyProviderError::SecureStore)?;
    decode_keychain_secret(&secret)
}

#[cfg(target_os = "macos")]
impl StorageKeyProvider for PlatformKeyProvider {
    fn get_or_create(
        &self,
        profile: &str,
        account_scope: &str,
    ) -> Result<StorageKey, KeyProviderError> {
        let identity = key_identity(profile, account_scope);
        let mut cached = self.key.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(key) = cached_key_for_identity(cached.as_ref(), &identity) {
            return Ok(key);
        }
        let entry = keyring::Entry::new(KEYCHAIN_SERVICE, &identity)
            .map_err(|_| KeyProviderError::SecureStore)?;
        let key = if let Some(key) = read_keychain_key(&entry)? {
            key
        } else {
            let legacy_identity = legacy_key_identity(profile, account_scope);
            let legacy_entry = keyring::Entry::new(KEYCHAIN_SERVICE, &legacy_identity)
                .map_err(|_| KeyProviderError::SecureStore)?;
            match read_keychain_key(&legacy_entry)? {
                Some(key) => key,
                None => create_keychain_key(&entry)?,
            }
        };
        *cached = Some(CachedKey {
            identity,
            key: key.clone(),
        });
        Ok(key)
    }

    fn clear_cached_key(&self) {
        *self.key.lock().unwrap_or_else(PoisonError::into_inner) = None;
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

    fn clear_cached_key(&self) {}
}

/// Returns the collision-free account name used for new Keychain records.
/// Length prefixes keep separators inside either scope from changing the
/// identity. Existing records are read through `legacy_key_identity` below.
fn key_identity(profile: &str, account_scope: &str) -> String {
    format!(
        "v2:{}:{profile}:{}:{account_scope}",
        profile.len(),
        account_scope.len()
    )
}

fn legacy_key_identity(profile: &str, account_scope: &str) -> String {
    // This was the account format before profile/account cache isolation was
    // added. Keep it for read compatibility with existing encrypted stores.
    format!("{profile}:{account_scope}")
}

#[cfg(test)]
mod tests {
    use super::{
        CachedKey, KeyProviderError, MemoryKeyProvider, PlatformKeyProvider, StorageKeyProvider,
        cached_key_for_identity, key_identity,
    };
    use siftivra_storage::STORAGE_KEY_BYTES;
    use std::sync::{Arc, Mutex, PoisonError};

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
    fn memory_provider_clear_drops_cache_and_reads_secure_store_again() {
        let provider = MemoryKeyProvider::with_secret(&[0x44; STORAGE_KEY_BYTES]);
        let first = provider.get_or_create("default", "default").unwrap();
        provider.replace_secret_for_test(&[0x55; STORAGE_KEY_BYTES]);

        provider.clear_cached_key();

        let second = provider.get_or_create("default", "default").unwrap();
        assert_eq!(
            first,
            siftivra_storage::StorageKey::from_bytes(&[0x44; STORAGE_KEY_BYTES]).unwrap()
        );
        assert_eq!(
            second,
            siftivra_storage::StorageKey::from_bytes(&[0x55; STORAGE_KEY_BYTES]).unwrap()
        );
    }

    #[test]
    fn platform_provider_clear_drops_cached_key_handle() {
        let key = siftivra_storage::StorageKey::from_bytes(&[0x66; STORAGE_KEY_BYTES]).unwrap();
        let provider = PlatformKeyProvider {
            key: Arc::new(Mutex::new(Some(CachedKey {
                identity: key_identity("profile", "account"),
                key,
            }))),
        };

        provider.clear_cached_key();

        assert!(
            provider
                .key
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_none()
        );
    }

    #[test]
    fn key_identity_does_not_merge_colon_containing_scopes() {
        assert_ne!(key_identity("a:b", "c"), key_identity("a", "b:c"));
        let provider = MemoryKeyProvider::default();
        let first = provider.get_or_create("a:b", "c").unwrap();
        let second = provider.get_or_create("a", "b:c").unwrap();
        assert_ne!(first, second);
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
    fn memory_provider_reads_legacy_identity_without_generating_a_new_key() {
        let secret = [0x44; STORAGE_KEY_BYTES];
        let provider = MemoryKeyProvider::with_secret(&secret);
        let key = provider.get_or_create("default", "default").unwrap();
        assert_eq!(
            key,
            siftivra_storage::StorageKey::from_bytes(&secret).unwrap()
        );
    }

    #[test]
    fn memory_provider_never_exposes_secret_in_error_text() {
        let provider = MemoryKeyProvider::with_secret(&[0x22; STORAGE_KEY_BYTES - 1]);
        let error = provider.get_or_create("default", "default").unwrap_err();
        assert!(!error.to_string().contains("22"));
    }

    #[test]
    fn platform_cache_does_not_reuse_a_key_for_another_identity() {
        let key = siftivra_storage::StorageKey::from_bytes(&[0x33; STORAGE_KEY_BYTES]).unwrap();
        let cached = CachedKey {
            identity: key_identity("profile", "account"),
            key: key.clone(),
        };
        assert_eq!(
            cached_key_for_identity(Some(&cached), &key_identity("profile", "account")),
            Some(key)
        );
        assert_eq!(
            cached_key_for_identity(Some(&cached), &key_identity("profile", "other")),
            None
        );
    }
}
