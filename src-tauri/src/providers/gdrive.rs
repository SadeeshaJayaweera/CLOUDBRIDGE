use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::providers::oauth::OAuthTokenBundle;
use crate::providers::rclone_ops::{rclone_create_folder, rclone_get_metadata, rclone_list_items};
use crate::providers::{
    AccountValidation, CloudItem, CloudProvider, ListPage, ProviderCapabilities, ProviderKind,
};
use crate::rclone::RcloneProcessManager;

pub const GDRIVE_AUTH_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
pub const GDRIVE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
pub const GDRIVE_SCOPES: &[&str] = &["https://www.googleapis.com/auth/drive"];

#[derive(Debug, Deserialize)]
struct DriveAboutResponse {
    user: Option<DriveUser>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DriveUser {
    display_name: Option<String>,
    email_address: Option<String>,
}

pub struct GoogleDriveProvider {
    rclone: Arc<RcloneProcessManager>,
}

impl GoogleDriveProvider {
    pub fn new(rclone: Arc<RcloneProcessManager>) -> Self {
        Self { rclone }
    }
}

#[async_trait]
impl CloudProvider for GoogleDriveProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::GoogleDrive
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            provider: ProviderKind::GoogleDrive,
            display_name: "Google Drive",
            supports_oauth_pkce: true,
            supports_resumable_upload: true,
            supports_delta_sync: true,
            supports_reliable_mod_time: true,
            supports_content_hash: true,
            supports_bidirectional_sync: true,
            limitations: vec![
                "Google Docs/Sheets/Slides are virtual formats and require export settings."
                    .to_string(),
                "Google Drive allows duplicate filenames in the same folder; CloudBridge detects duplicates before migration."
                    .to_string(),
                "Public distribution requires Google OAuth app verification for Drive scopes."
                    .to_string(),
            ],
        }
    }

    async fn validate_connection(&self, secret_payload: &str) -> AppResult<AccountValidation> {
        let bundle: OAuthTokenBundle = serde_json::from_str(secret_payload)
            .map_err(|e| AppError::Provider(format!("Invalid Google Drive token payload: {e}")))?;

        let client = reqwest::Client::new();
        let resp = client
            .get("https://www.googleapis.com/drive/v3/about?fields=user(displayName,emailAddress)")
            .bearer_auth(&bundle.access_token)
            .send()
            .await
            .map_err(|e| AppError::Provider(format!("Google Drive API request failed: {e}")))?;

        if resp.status().is_success() {
            let about: DriveAboutResponse = resp
                .json()
                .await
                .map_err(|e| AppError::Provider(format!("Invalid Google Drive response: {e}")))?;

            let user = about.user.unwrap_or(DriveUser {
                display_name: None,
                email_address: None,
            });
            let identifier = user
                .email_address
                .unwrap_or_else(|| "google-drive-user".to_string());
            let display = user.display_name.unwrap_or_else(|| identifier.clone());

            return Ok(AccountValidation {
                valid: true,
                account_identifier: identifier,
                display_name: display,
                message: None,
            });
        }

        // Fallback: validate via Rclone's Drive backend directly (handles Rclone's built-in
        // OAuth client when direct `drive/v3/about` calls return 403).
        match self.list_items(secret_payload, "/", None).await {
            Ok(_) => Ok(AccountValidation {
                valid: true,
                account_identifier: "google-drive-oauth".to_string(),
                display_name: "Google Drive".to_string(),
                message: None,
            }),
            Err(err) => Ok(AccountValidation {
                valid: false,
                account_identifier: String::new(),
                display_name: String::new(),
                message: Some(format!(
                    "Google Drive validation failed (HTTP {}): {}",
                    resp.status(),
                    err
                )),
            }),
        }
    }

    async fn list_items(
        &self,
        secret_payload: &str,
        folder_path: &str,
        _cursor: Option<&str>,
    ) -> AppResult<ListPage> {
        let section = self.build_rclone_remote_section("cb_src", secret_payload)?;
        rclone_list_items(&self.rclone, &section, "cb_src", folder_path).await
    }

    async fn get_metadata(&self, secret_payload: &str, item_path: &str) -> AppResult<CloudItem> {
        let section = self.build_rclone_remote_section("cb_src", secret_payload)?;
        rclone_get_metadata(&self.rclone, &section, "cb_src", item_path).await
    }

    async fn create_folder(&self, secret_payload: &str, folder_path: &str) -> AppResult<CloudItem> {
        let section = self.build_rclone_remote_section("cb_src", secret_payload)?;
        rclone_create_folder(&self.rclone, &section, "cb_src", folder_path).await
    }

    fn build_rclone_remote_section(
        &self,
        remote_name: &str,
        secret_payload: &str,
    ) -> AppResult<String> {
        let bundle: OAuthTokenBundle = serde_json::from_str(secret_payload)
            .map_err(|e| AppError::Provider(format!("Invalid Google Drive token payload: {e}")))?;

        let rclone_token = serde_json::json!({
            "access_token": bundle.access_token,
            "token_type": bundle.token_type.unwrap_or_else(|| "Bearer".to_string()),
            "refresh_token": bundle.refresh_token.unwrap_or_default(),
            "expiry": bundle.expires_at.unwrap_or_else(|| "2099-01-01T00:00:00Z".to_string()),
        });

        let client_id_line = if bundle.client_id.trim().is_empty() {
            String::new()
        } else {
            format!("client_id = {}\n", bundle.client_id.trim())
        };
        // WHY: Google Desktop OAuth clients require client_secret in rclone.conf for token refresh.
        let client_secret_line = bundle
            .client_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("client_secret = {s}\n"))
            .unwrap_or_default();

        Ok(format!(
            "[{remote_name}]\ntype = drive\n{client_id_line}{client_secret_line}token = {rclone_token}\nscope = drive\n"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_gdrive_rclone_section() {
        let provider = GoogleDriveProvider::new(Arc::new(RcloneProcessManager::discover()));
        let payload = serde_json::to_string(&OAuthTokenBundle {
            access_token: "g-acc-123".to_string(),
            refresh_token: Some("g-ref-456".to_string()),
            expires_at: None,
            token_type: Some("Bearer".to_string()),
            client_id: "google-client-id".to_string(),
            client_secret: None,
        })
        .unwrap();

        let section = provider
            .build_rclone_remote_section("gd_remote", &payload)
            .unwrap();
        assert!(section.contains("[gd_remote]"));
        assert!(section.contains("type = drive"));
        assert!(section.contains("google-client-id"));
    }
}
