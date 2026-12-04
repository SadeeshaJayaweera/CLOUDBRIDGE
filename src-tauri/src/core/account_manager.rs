use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use uuid::Uuid;

use crate::db::{AccountRecord, DatabaseManager};
use crate::error::{AppError, AppResult};
use crate::providers::gdrive::{GDRIVE_AUTH_ENDPOINT, GDRIVE_SCOPES, GDRIVE_TOKEN_ENDPOINT};
use crate::providers::mega::MegaCredentialBundle;
use crate::providers::oauth::{
    await_loopback_code, bind_loopback_listener, build_authorize_url, exchange_code_pkce,
    generate_pkce, is_token_expiring_soon, refresh_oauth_token, OAuthTokenBundle,
};
use crate::providers::onedrive::{
    ONEDRIVE_AUTH_ENDPOINT, ONEDRIVE_SCOPES, ONEDRIVE_TOKEN_ENDPOINT,
};
use crate::providers::{AccountValidation, ProviderKind, ProviderRegistry};
use crate::rclone::{EphemeralConfigFile, RcloneProcessManager, RcloneSubcommand};
use crate::security::CredentialManager;

pub struct AccountManager {
    db: Arc<DatabaseManager>,
    credentials: Arc<CredentialManager>,
    registry: Arc<ProviderRegistry>,
    rclone: Arc<RcloneProcessManager>,
    authorize_lock: tokio::sync::Mutex<()>,
    pending_auth_cancel: std::sync::Mutex<Option<tokio::sync::watch::Sender<bool>>>,
}

impl AccountManager {
    pub fn new(
        db: Arc<DatabaseManager>,
        credentials: Arc<CredentialManager>,
        registry: Arc<ProviderRegistry>,
        rclone: Arc<RcloneProcessManager>,
    ) -> Self {
        Self {
            db,
            credentials,
            registry,
            rclone,
            authorize_lock: tokio::sync::Mutex::new(()),
            pending_auth_cancel: std::sync::Mutex::new(None),
        }
    }

    pub fn list_accounts(&self) -> AppResult<Vec<AccountRecord>> {
        self.db.list_accounts()
    }

    pub async fn connect_oauth_account(
        &self,
        provider_kind: ProviderKind,
        client_id: &str,
        client_secret: Option<&str>,
    ) -> AppResult<AccountRecord> {
        let setting_key = format!("oauth.{}.client_id", provider_kind.as_str());
        let env_key = match provider_kind {
            ProviderKind::OneDrive => "CLOUDBRIDGE_ONEDRIVE_CLIENT_ID",
            ProviderKind::GoogleDrive => "CLOUDBRIDGE_GDRIVE_CLIENT_ID",
            ProviderKind::Mega => "",
        };

        let resolved_client_id = if !client_id.trim().is_empty() {
            let trimmed = client_id.trim().to_string();
            let _ = self.db.set_setting(&setting_key, &trimmed);
            trimmed
        } else if let Ok(env_val) = std::env::var(env_key) {
            env_val.trim().to_string()
        } else if let Ok(Some(saved)) = self.db.get_setting(&setting_key) {
            saved
        } else {
            String::new()
        };

        let trimmed_client_id = resolved_client_id.trim();
        if trimmed_client_id.is_empty() {
            return self.connect_via_rclone_authorize(provider_kind).await;
        }

        let (auth_ep, token_ep, scopes) = match provider_kind {
            ProviderKind::OneDrive => (
                ONEDRIVE_AUTH_ENDPOINT,
                ONEDRIVE_TOKEN_ENDPOINT,
                ONEDRIVE_SCOPES,
            ),
            ProviderKind::GoogleDrive => {
                (GDRIVE_AUTH_ENDPOINT, GDRIVE_TOKEN_ENDPOINT, GDRIVE_SCOPES)
            }
            ProviderKind::Mega => {
                return Err(AppError::NotSupported(
                    "MEGA uses email/password authentication rather than OAuth 2.0".to_string(),
                ))
            }
        };

        let (listener, redirect_uri) = bind_loopback_listener().await?;
        let pkce = generate_pkce();
        let auth_url =
            build_authorize_url(auth_ep, trimmed_client_id, &redirect_uri, scopes, &pkce)?;
        open_system_browser(&auth_url)?;

        let code = await_loopback_code(listener, &pkce.state).await?;
        let bundle = exchange_code_pkce(
            token_ep,
            trimmed_client_id,
            client_secret,
            &code,
            &redirect_uri,
            &pkce.verifier,
        )
        .await?;

        let payload =
            serde_json::to_string(&bundle).map_err(|e| AppError::Internal(e.to_string()))?;
        let provider = self.registry.get(provider_kind)?;
        let validation = provider.validate_connection(&payload).await?;
        if !validation.valid {
            return Err(AppError::Provider(validation.message.unwrap_or_else(
                || format!("{} account validation failed", provider_kind.display_name()),
            )));
        }

        self.save_validated_account(provider_kind, validation, &payload)
    }

    /// Uses the bundled Rclone sidecar's built-in OAuth flow (`rclone authorize`)
    /// so users can sign in with OneDrive or Google Drive without registering an Azure/GCP app.
    pub async fn connect_via_rclone_authorize(
        &self,
        provider_kind: ProviderKind,
    ) -> AppResult<AccountRecord> {
        let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
        if let Ok(mut guard) = self.pending_auth_cancel.lock() {
            if let Some(prev) = guard.replace(cancel_tx) {
                let _ = prev.send(true);
            }
        }
        let _auth_guard = self.authorize_lock.lock().await;

        // Clean up any orphaned CloudBridge `rclone authorize` child left behind by a prior
        // hot-reload or crash so port 53682 is free.
        #[cfg(unix)]
        {
            let _ = std::process::Command::new("pkill")
                .args(["-f", "binaries/rclone.*authorize"])
                .status();
        }

        let backend = match provider_kind {
            ProviderKind::OneDrive => "onedrive",
            ProviderKind::GoogleDrive => "drive",
            ProviderKind::Mega => {
                return Err(AppError::NotSupported(
                    "MEGA uses email/password authentication".to_string(),
                ))
            }
        };

        let cfg = EphemeralConfigFile::create("")?;
        let output = self
            .rclone
            .run_cancellable_with_config(
                &cfg,
                RcloneSubcommand::Authorize,
                &[backend.to_string()],
                cancel_rx,
                Duration::from_secs(180),
            )
            .await?;

        let token_json = extract_rclone_authorize_json(&output)?;
        #[derive(serde::Deserialize)]
        struct RcloneRawToken {
            access_token: String,
            refresh_token: Option<String>,
            expiry: Option<String>,
            token_type: Option<String>,
        }
        let raw: RcloneRawToken = serde_json::from_str(&token_json)
            .map_err(|e| AppError::Provider(format!("Invalid Rclone OAuth token JSON: {e}")))?;

        let bundle = OAuthTokenBundle {
            access_token: raw.access_token,
            refresh_token: raw.refresh_token,
            expires_at: raw.expiry,
            token_type: raw.token_type,
            client_id: String::new(),
            client_secret: None,
        };
        let payload =
            serde_json::to_string(&bundle).map_err(|e| AppError::Internal(e.to_string()))?;

        let provider = self.registry.get(provider_kind)?;
        let validation = provider.validate_connection(&payload).await?;
        if !validation.valid {
            return Err(AppError::Provider(validation.message.unwrap_or_else(
                || format!("{} account validation failed", provider_kind.display_name()),
            )));
        }

        self.save_validated_account(provider_kind, validation, &payload)
    }

    pub async fn connect_mega_account(
        &self,
        email: &str,
        password: &str,
    ) -> AppResult<AccountRecord> {
        let trimmed_email = email.trim();
        if trimmed_email.is_empty() || password.is_empty() {
            return Err(AppError::Validation(
                "MEGA email and password are required".to_string(),
            ));
        }

        let cfg = EphemeralConfigFile::create("")?;
        let obscured = self
            .rclone
            .run_with_config(
                &cfg,
                RcloneSubcommand::Obscure,
                &[password.to_string()],
                Duration::from_secs(10),
            )
            .await?
            .trim()
            .to_string();

        let payload = serde_json::to_string(&MegaCredentialBundle {
            email: trimmed_email.to_string(),
            obscured_password: obscured,
            two_factor_code: None,
        })
        .map_err(|e| AppError::Internal(e.to_string()))?;

        let provider = self.registry.get(ProviderKind::Mega)?;
        let validation = provider.validate_connection(&payload).await?;
        if !validation.valid {
            return Err(AppError::Provider(validation.message.unwrap_or_else(
                || "MEGA credential validation failed".to_string(),
            )));
        }

        self.save_validated_account(ProviderKind::Mega, validation, &payload)
    }

    pub fn save_validated_account(
        &self,
        provider: ProviderKind,
        validation: AccountValidation,
        secret_payload: &str,
    ) -> AppResult<AccountRecord> {
        let id = Uuid::new_v4().to_string();
        let credential_ref = format!("acct_{}_{}", provider.as_str(), id);
        self.credentials
            .store_secret(&credential_ref, secret_payload)?;

        let now = Utc::now().to_rfc3339();
        let record = AccountRecord {
            id,
            provider: provider.as_str().to_string(),
            display_name: validation.display_name,
            account_identifier: validation.account_identifier,
            status: "connected".to_string(),
            credential_ref,
            last_validated_at: Some(now.clone()),
            created_at: now.clone(),
            updated_at: now,
        };

        if let Err(err) = self.db.upsert_account(&record) {
            let _ = self.credentials.delete_secret(&record.credential_ref);
            return Err(err);
        }

        let _ = self.db.record_activity(
            "account",
            "connect",
            &format!(
                "Connected {} account ({})",
                provider.display_name(),
                record.account_identifier
            ),
            "info",
        );

        Ok(record)
    }

    /// Loads the account's secret from the OS keyring and automatically refreshes OAuth tokens
    /// if they are within 5 minutes of expiry (when a refresh token and client_id are present).
    pub async fn ensure_fresh_secret(&self, account_id: &str) -> AppResult<String> {
        load_fresh_secret(&self.db, &self.credentials, account_id).await
    }

    pub async fn validate_account(&self, account_id: &str) -> AppResult<AccountRecord> {
        let account = self.db.get_account(account_id)?;
        let kind = ProviderKind::parse(&account.provider)?;
        let provider = self.registry.get(kind)?;
        let secret = self.ensure_fresh_secret(account_id).await?;

        let validation = provider.validate_connection(&secret).await?;
        let now = Utc::now().to_rfc3339();
        let next_status = if validation.valid {
            "connected"
        } else {
            "expired"
        };
        self.db
            .update_account_status(account_id, next_status, Some(&now))?;
        self.db.get_account(account_id)
    }

    pub fn disconnect_account(&self, account_id: &str) -> AppResult<()> {
        let account = self.db.get_account(account_id)?;
        let (transfers, sync_profiles) = self.db.count_account_references(account_id)?;
        if transfers > 0 || sync_profiles > 0 {
            return Err(AppError::Validation(format!(
                "Cannot disconnect account while {transfers} transfer(s) and {sync_profiles} sync profile(s) reference it."
            )));
        }
        self.credentials.delete_secret(&account.credential_ref)?;
        self.db.delete_account(account_id)?;
        let _ = self.db.record_activity(
            "account",
            "disconnect",
            &format!("Disconnected {} account", account.account_identifier),
            "info",
        );
        Ok(())
    }
}

pub fn extract_rclone_authorize_json(output: &str) -> AppResult<String> {
    for line in output.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('{') && trimmed.ends_with('}') && trimmed.contains("access_token") {
            return Ok(trimmed.to_string());
        }
    }
    Err(AppError::Provider(
        "Did not receive an OAuth token from Rclone authorize".to_string(),
    ))
}

fn open_system_browser(url: &str) -> AppResult<()> {
    if !url.starts_with("https://") {
        return Err(AppError::Security(
            "Refusing to open non-HTTPS authorization URL".to_string(),
        ));
    }
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(url).status();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", "start", "", url])
        .status();
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(url).status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(AppError::Internal(format!(
            "Failed to open system browser (exit {s})"
        ))),
        Err(e) => Err(AppError::Internal(format!(
            "Failed to launch system browser: {e}"
        ))),
    }
}

/// Loads an account secret from the OS keyring and refreshes custom-client OAuth tokens
/// when they are within 5 minutes of expiry.
pub async fn load_fresh_secret(
    db: &DatabaseManager,
    credentials: &CredentialManager,
    account_id: &str,
) -> AppResult<String> {
    let account = db.get_account(account_id)?;
    let kind = ProviderKind::parse(&account.provider)?;
    let secret = credentials.load_secret(&account.credential_ref)?;

    let token_endpoint = match kind {
        ProviderKind::OneDrive => ONEDRIVE_TOKEN_ENDPOINT,
        ProviderKind::GoogleDrive => GDRIVE_TOKEN_ENDPOINT,
        ProviderKind::Mega => return Ok(secret),
    };

    if let Ok(bundle) = serde_json::from_str::<OAuthTokenBundle>(&secret) {
        if is_token_expiring_soon(&bundle, 300)
            && bundle.refresh_token.is_some()
            && !bundle.client_id.trim().is_empty()
        {
            let refreshed = refresh_oauth_token(token_endpoint, &bundle).await?;
            let updated_payload = serde_json::to_string(&refreshed)
                .map_err(|e| AppError::Internal(e.to_string()))?;
            credentials.store_secret(&account.credential_ref, &updated_payload)?;
            return Ok(updated_payload);
        }
    }

    Ok(secret)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::InMemoryCredentialBackend;
    use tempfile::TempDir;

    #[test]
    fn saves_and_disconnects_account_without_storing_secret_in_sqlite() {
        let dir = TempDir::new().unwrap();
        let db = Arc::new(DatabaseManager::open(&dir.path().join("cb.db")).unwrap());
        let creds = Arc::new(CredentialManager::with_backend(Arc::new(
            InMemoryCredentialBackend::default(),
        )));
        let rclone = Arc::new(RcloneProcessManager::discover());
        let registry = Arc::new(ProviderRegistry::new());
        let mgr = AccountManager::new(db.clone(), creds.clone(), registry, rclone);

        let record = mgr
            .save_validated_account(
                ProviderKind::OneDrive,
                AccountValidation {
                    valid: true,
                    account_identifier: "alex@example.com".to_string(),
                    display_name: "Alex".to_string(),
                    message: None,
                },
                r#"{"accessToken":"super-secret-token"}"#,
            )
            .unwrap();

        assert_eq!(mgr.list_accounts().unwrap().len(), 1);
        assert!(creds.load_secret(&record.credential_ref).is_ok());

        mgr.disconnect_account(&record.id).unwrap();
        assert!(mgr.list_accounts().unwrap().is_empty());
        assert!(creds.load_secret(&record.credential_ref).is_err());
    }
}
