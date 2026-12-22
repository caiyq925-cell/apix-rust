//! OS keychain adapters. Secret values only pass through this module into the platform
//! credential store; nothing is persisted in workspace files, SQLite, blobs or logs.
//!
//! Production implementation uses `keyring` (Windows Credential Manager / macOS Keychain).
//! On platforms without a supported native keychain (including Linux in this task) every
//! operation returns `KeychainError::Unavailable`; we never fall back to the crate's mock
//! credential store or to plaintext files.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use apix_core::domain::{is_safe_secret_account, KeychainError, KeychainPort};

/// In-memory keychain used by tests. Values stay in process memory only.
/// No `Debug` implementation is provided so accidental formatting cannot expose values.
#[derive(Default)]
pub struct MemoryKeychain {
    entries: Mutex<BTreeMap<String, String>>,
    unavailable: AtomicBool,
}

impl MemoryKeychain {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simulates a missing/unavailable OS keychain service (for example Linux without a
    /// secret service). No write ever falls back to a file or plaintext store.
    pub fn set_unavailable(&self, value: bool) {
        self.unavailable.store(value, Ordering::SeqCst);
    }

    /// Lists stored account names (never secret values) for assertions/diagnostics.
    pub fn accounts(&self) -> Vec<String> {
        self.entries
            .lock()
            .map(|entries| entries.keys().cloned().collect())
            .unwrap_or_default()
    }

    pub fn contains(&self, account: &str) -> bool {
        self.entries
            .lock()
            .map(|entries| entries.contains_key(account))
            .unwrap_or(false)
    }
}

impl KeychainPort for MemoryKeychain {
    fn set_secret(&self, account: &str, value: &str) -> Result<(), KeychainError> {
        if self.unavailable.load(Ordering::SeqCst) {
            return Err(KeychainError::Unavailable);
        }
        if !is_safe_secret_account(account) {
            return Err(KeychainError::Io);
        }
        let mut entries = self.entries.lock().map_err(|_| KeychainError::Io)?;
        entries.insert(account.to_owned(), value.to_owned());
        Ok(())
    }

    fn get_secret(&self, account: &str) -> Result<String, KeychainError> {
        if self.unavailable.load(Ordering::SeqCst) {
            return Err(KeychainError::Unavailable);
        }
        if !is_safe_secret_account(account) {
            return Err(KeychainError::Io);
        }
        let entries = self.entries.lock().map_err(|_| KeychainError::Io)?;
        entries.get(account).cloned().ok_or(KeychainError::NotFound)
    }

    fn delete_secret(&self, account: &str) -> Result<(), KeychainError> {
        if self.unavailable.load(Ordering::SeqCst) {
            return Err(KeychainError::Unavailable);
        }
        if !is_safe_secret_account(account) {
            return Err(KeychainError::Io);
        }
        let mut entries = self.entries.lock().map_err(|_| KeychainError::Io)?;
        if entries.remove(account).is_some() {
            Ok(())
        } else {
            Err(KeychainError::NotFound)
        }
    }

    fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
        if self.unavailable.load(Ordering::SeqCst) {
            return Err(KeychainError::Unavailable);
        }
        let entries = self.entries.lock().map_err(|_| KeychainError::Io)?;
        Ok(entries.keys().cloned().collect())
    }
}

#[cfg(any(target_os = "windows", target_os = "macos"))]
mod platform {
    use super::*;
    use std::collections::BTreeSet;

    use apix_core::domain::KEYCHAIN_SERVICE;

    /// Native `keyring` backed store. `keyring` does not expose platform-wide enumeration on
    /// Windows/macOS, so `list_accounts` is a best-effort in-process registry; deletion cleanup
    /// always also targets the configuration's canonical SecretRef account directly.
    pub struct KeyringKeychain {
        accounts: Mutex<BTreeSet<String>>,
    }

    impl Default for KeyringKeychain {
        fn default() -> Self {
            Self::new()
        }
    }

    impl KeyringKeychain {
        pub fn new() -> Self {
            Self {
                accounts: Mutex::new(BTreeSet::new()),
            }
        }

        fn entry(account: &str) -> Result<keyring::Entry, KeychainError> {
            if !is_safe_secret_account(account) {
                return Err(KeychainError::Io);
            }
            keyring::Entry::new(KEYCHAIN_SERVICE, account).map_err(map_keyring_error)
        }
    }

    fn map_keyring_error(error: keyring::Error) -> KeychainError {
        match error {
            keyring::Error::NoEntry => KeychainError::NotFound,
            keyring::Error::NoStorageAccess(_) => KeychainError::Unavailable,
            _ => KeychainError::Io,
        }
    }

    impl KeychainPort for KeyringKeychain {
        fn set_secret(&self, account: &str, value: &str) -> Result<(), KeychainError> {
            let entry = Self::entry(account)?;
            entry.set_password(value).map_err(map_keyring_error)?;
            if let Ok(mut accounts) = self.accounts.lock() {
                accounts.insert(account.to_owned());
            }
            Ok(())
        }

        fn get_secret(&self, account: &str) -> Result<String, KeychainError> {
            let entry = Self::entry(account)?;
            entry.get_password().map_err(map_keyring_error)
        }

        fn delete_secret(&self, account: &str) -> Result<(), KeychainError> {
            let entry = Self::entry(account)?;
            let result = entry.delete_credential().map_err(map_keyring_error);
            if matches!(result, Ok(()) | Err(KeychainError::NotFound)) {
                if let Ok(mut accounts) = self.accounts.lock() {
                    accounts.remove(account);
                }
            }
            result
        }

        fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
            self.accounts
                .lock()
                .map(|accounts| accounts.iter().cloned().collect())
                .map_err(|_| KeychainError::Io)
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
mod platform {
    use super::*;

    /// No supported native secret service is configured on this platform (Linux in v0.1).
    /// Every operation fails explicitly with `Unavailable`; there is no plaintext fallback.
    pub struct KeyringKeychain;

    impl Default for KeyringKeychain {
        fn default() -> Self {
            Self::new()
        }
    }

    impl KeyringKeychain {
        pub fn new() -> Self {
            Self
        }
    }

    impl KeychainPort for KeyringKeychain {
        fn set_secret(&self, _account: &str, _value: &str) -> Result<(), KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn get_secret(&self, _account: &str) -> Result<String, KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn delete_secret(&self, _account: &str) -> Result<(), KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
            Err(KeychainError::Unavailable)
        }
    }
}

pub use platform::KeyringKeychain;

#[cfg(test)]
mod tests {
    use super::*;
    use apix_core::domain::SecretRef;
    use std::sync::Arc;

    #[test]
    fn memory_keychain_supports_write_overwrite_read_delete_list_and_not_found() {
        let keychain = MemoryKeychain::new();
        let account =
            SecretRef::from_account("auth/auth-0123456789abcdef0123456789abcdef/token").unwrap();
        let account = account.account();
        assert_eq!(
            keychain.get_secret(account).unwrap_err(),
            KeychainError::NotFound
        );
        assert!(keychain.accounts().is_empty());

        keychain
            .set_secret(account, "first-synthetic-value")
            .unwrap();
        keychain
            .set_secret(account, "second-synthetic-value")
            .unwrap();
        assert_eq!(
            keychain.get_secret(account).unwrap(),
            "second-synthetic-value"
        );
        assert_eq!(keychain.list_accounts().unwrap(), vec![account.to_owned()]);
        assert!(keychain.contains(account));

        keychain.delete_secret(account).unwrap();
        assert_eq!(
            keychain.get_secret(account).unwrap_err(),
            KeychainError::NotFound
        );
        assert_eq!(
            keychain.delete_secret(account).unwrap_err(),
            KeychainError::NotFound
        );
    }

    #[test]
    fn memory_keychain_unavailable_rejects_every_operation_without_writing() {
        let keychain = Arc::new(MemoryKeychain::new());
        keychain.set_unavailable(true);
        let account = "auth/auth-0123456789abcdef0123456789abcdef/token";
        assert_eq!(
            keychain.set_secret(account, "synthetic").unwrap_err(),
            KeychainError::Unavailable
        );
        assert_eq!(
            keychain.get_secret(account).unwrap_err(),
            KeychainError::Unavailable
        );
        assert_eq!(
            keychain.delete_secret(account).unwrap_err(),
            KeychainError::Unavailable
        );
        assert_eq!(
            keychain.list_accounts().unwrap_err(),
            KeychainError::Unavailable
        );
        assert!(keychain.accounts().is_empty());
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    #[test]
    fn keyring_adapter_rejects_unsafe_accounts_before_os_access() {
        let keychain = KeyringKeychain::new();
        for bad in ["", "../escape", "auth//token", "auth/token/"] {
            assert_eq!(
                keychain.set_secret(bad, "synthetic").unwrap_err(),
                KeychainError::Io
            );
            assert_eq!(keychain.get_secret(bad).unwrap_err(), KeychainError::Io);
            assert_eq!(keychain.delete_secret(bad).unwrap_err(), KeychainError::Io);
        }
        assert!(keychain.list_accounts().unwrap().is_empty());
    }

    #[test]
    fn memory_keychain_rejects_unsafe_accounts() {
        let keychain = MemoryKeychain::new();
        for bad in [
            "",
            "auth/../escape/token",
            "auth//token",
            "/auth/token",
            "auth/token/",
        ] {
            assert_eq!(
                keychain.set_secret(bad, "synthetic").unwrap_err(),
                KeychainError::Io
            );
            assert_eq!(keychain.get_secret(bad).unwrap_err(), KeychainError::Io);
            assert_eq!(keychain.delete_secret(bad).unwrap_err(), KeychainError::Io);
        }
    }
}
