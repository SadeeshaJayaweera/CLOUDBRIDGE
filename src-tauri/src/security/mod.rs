use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use zeroize::Zeroize;

use crate::error::{AppError, AppResult};

const SERVICE_NAME: &str = "org.cloudbridge.desktop";

pub trait CredentialBackend: Send + Sync {
    fn store(&self, account_key: &str, secret: &str) -> AppResult<()>;
    fn load(&self, account_key: &str) -> AppResult<String>;
    fn delete(&self, account_key: &str) -> AppResult<()>;
}

/// Production backend backed by macOS Keychain or Windows Credential Manager.
pub struct OsKeyringBackend;

impl CredentialBackend for OsKeyringBackend {
    fn store(&self, account_key: &str, secret: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(SERVICE_NAME, account_key)
            .map_err(|e| AppError::Security(format!("Keyring entry error: {e}")))?;
        entry.set_password(secret).map_err(|e| {
            AppError::Security(format!("Failed to store credential in OS keyring: {e}"))
        })
    }

    fn load(&self, account_key: &str) -> AppResult<String> {
        let entry = keyring::Entry::new(SERVICE_NAME, account_key)
            .map_err(|e| AppError::Security(format!("Keyring entry error: {e}")))?;
        entry.get_password().map_err(|e| {
            AppError::Security(format!(
                "Failed to retrieve credential from OS keyring: {e}"
            ))
        })
    }

    fn delete(&self, account_key: &str) -> AppResult<()> {
        let entry = keyring::Entry::new(SERVICE_NAME, account_key)
            .map_err(|e| AppError::Security(format!("Keyring entry error: {e}")))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(AppError::Security(format!(
                "Failed to delete credential from OS keyring: {e}"
            ))),
        }
    }
}

/// Ephemeral in-memory backend for automated tests (never persisted to disk).
#[derive(Default)]
pub struct InMemoryCredentialBackend {
    entries: Mutex<HashMap<String, String>>,
}

impl CredentialBackend for InMemoryCredentialBackend {
    fn store(&self, account_key: &str, secret: &str) -> AppResult<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| AppError::Security("Credential store lock poisoned".to_string()))?;
        guard.insert(account_key.to_string(), secret.to_string());
        Ok(())
    }

    fn load(&self, account_key: &str) -> AppResult<String> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| AppError::Security("Credential store lock poisoned".to_string()))?;
        guard
            .get(account_key)
            .cloned()
            .ok_or_else(|| AppError::Security("Credential not found".to_string()))
    }

    fn delete(&self, account_key: &str) -> AppResult<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| AppError::Security("Credential store lock poisoned".to_string()))?;
        if let Some(mut old) = guard.remove(account_key) {
            old.zeroize();
        }
        Ok(())
    }
}

pub struct CredentialManager {
    backend: Arc<dyn CredentialBackend>,
}

impl CredentialManager {
    pub fn os_default() -> Self {
        Self {
            backend: Arc::new(OsKeyringBackend),
        }
    }

    pub fn with_backend(backend: Arc<dyn CredentialBackend>) -> Self {
        Self { backend }
    }

    pub fn store_secret(&self, credential_ref: &str, secret: &str) -> AppResult<()> {
        validate_credential_ref(credential_ref)?;
        if secret.trim().is_empty() {
            return Err(AppError::Validation(
                "Credential payload must not be empty".to_string(),
            ));
        }
        self.backend.store(credential_ref, secret)
    }

    pub fn load_secret(&self, credential_ref: &str) -> AppResult<String> {
        validate_credential_ref(credential_ref)?;
        self.backend.load(credential_ref)
    }

    pub fn delete_secret(&self, credential_ref: &str) -> AppResult<()> {
        validate_credential_ref(credential_ref)?;
        self.backend.delete(credential_ref)
    }
}

fn validate_credential_ref(credential_ref: &str) -> AppResult<()> {
    if credential_ref.trim().is_empty()
        || credential_ref.len() > 128
        || !credential_ref
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(AppError::Validation(
            "Invalid credential reference identifier".to_string(),
        ));
    }
    Ok(())
}

/// Redacts OAuth tokens, passwords, and secrets from diagnostic text.
pub fn redact_sensitive(input: &str) -> String {
    let sensitive_keys = [
        "access_token",
        "refresh_token",
        "client_secret",
        "password",
        "pass",
        "token",
        "authorization",
    ];

    let mut out_lines = Vec::new();
    for line in input.lines() {
        let lower = line.to_ascii_lowercase();
        if sensitive_keys.iter().any(|k| lower.contains(k)) {
            if let Some(eq_idx) = line.find('=') {
                let prefix = &line[..=eq_idx];
                out_lines.push(format!("{prefix}[REDACTED]"));
                continue;
            }
            if let Some(colon_idx) = line.find(':') {
                let prefix = &line[..=colon_idx];
                out_lines.push(format!("{prefix} [REDACTED]"));
                continue;
            }
            out_lines.push("[REDACTED_SENSITIVE_LINE]".to_string());
        } else {
            out_lines.push(line.to_string());
        }
    }
    out_lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_loads_and_deletes_secrets_via_backend() {
        let mgr = CredentialManager::with_backend(Arc::new(InMemoryCredentialBackend::default()));
        mgr.store_secret("acct_onedrive_1", r#"{"access_token":"secret"}"#)
            .expect("store should succeed");

        let loaded = mgr
            .load_secret("acct_onedrive_1")
            .expect("load should succeed");
        assert!(loaded.contains("secret"));

        mgr.delete_secret("acct_onedrive_1")
            .expect("delete should succeed");
        assert!(mgr.load_secret("acct_onedrive_1").is_err());
    }

    #[test]
    fn rejects_invalid_credential_refs() {
        let mgr = CredentialManager::with_backend(Arc::new(InMemoryCredentialBackend::default()));
        assert!(mgr.store_secret("../evil", "secret").is_err());
        assert!(mgr.store_secret("", "secret").is_err());
    }

    #[test]
    fn redacts_tokens_and_passwords_from_diagnostics() {
        let raw = "status=ok\nrefresh_token = super-secret-xyz\nAuthorization: Bearer abc123\npass = hunter2";
        let clean = redact_sensitive(raw);
        assert!(!clean.contains("super-secret-xyz"));
        assert!(!clean.contains("abc123"));
        assert!(!clean.contains("hunter2"));
        assert!(clean.contains("status=ok"));
        assert!(clean.contains("[REDACTED]"));
    }
}
