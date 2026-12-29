use domain::{DomainError, DomainResult, SecretStore};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

pub const DEFAULT_KEYCHAIN_SERVICE: &str = "com.srj101.ai-sales-os";

/// Production macOS Keychain secret store.
pub struct MacOsKeychainStore {
    service: String,
}

impl MacOsKeychainStore {
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    pub fn default_service() -> Self {
        Self::new(DEFAULT_KEYCHAIN_SERVICE)
    }

    fn entry(&self, reference: &str) -> DomainResult<keyring::Entry> {
        keyring::Entry::new(&self.service, reference)
            .map_err(|e| DomainError::Security(format!("keychain entry error: {e}")))
    }
}

impl SecretStore for MacOsKeychainStore {
    fn set_secret(&self, reference: &str, secret: &str) -> DomainResult<()> {
        self.entry(reference)?
            .set_password(secret)
            .map_err(|e| DomainError::Security(format!("keychain set error: {e}")))
    }

    fn get_secret(&self, reference: &str) -> DomainResult<Option<String>> {
        match self.entry(reference)?.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(DomainError::Security(format!("keychain get error: {e}"))),
        }
    }

    fn delete_secret(&self, reference: &str) -> DomainResult<()> {
        match self.entry(reference)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(DomainError::Security(format!("keychain delete error: {e}"))),
        }
    }
}

/// Thread-safe in-memory secret store for tests and dry-runs (never touches real macOS Keychain).
#[derive(Default, Clone)]
pub struct InMemorySecretStore {
    inner: Arc<RwLock<HashMap<String, String>>>,
}

impl InMemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for InMemorySecretStore {
    fn set_secret(&self, reference: &str, secret: &str) -> DomainResult<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| DomainError::Security("secret store lock poisoned".into()))?;
        guard.insert(reference.to_string(), secret.to_string());
        Ok(())
    }

    fn get_secret(&self, reference: &str) -> DomainResult<Option<String>> {
        let guard = self
            .inner
            .read()
            .map_err(|_| DomainError::Security("secret store lock poisoned".into()))?;
        Ok(guard.get(reference).cloned())
    }

    fn delete_secret(&self, reference: &str) -> DomainResult<()> {
        let mut guard = self
            .inner
            .write()
            .map_err(|_| DomainError::Security("secret store lock poisoned".into()))?;
        guard.remove(reference);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_memory_secret_store_crud() {
        let store = InMemorySecretStore::new();
        assert_eq!(store.get_secret("smtp/1").unwrap(), None);
        store.set_secret("smtp/1", "super-secret").unwrap();
        assert_eq!(
            store.get_secret("smtp/1").unwrap(),
            Some("super-secret".into())
        );
        store.delete_secret("smtp/1").unwrap();
        assert_eq!(store.get_secret("smtp/1").unwrap(), None);
    }
}
