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

pub const ONEDRIVE_AUTH_ENDPOINT: &str =
    "https://login.microsoftonline.com/common/oauth2/v2.0/authorize";
pub const ONEDRIVE_TOKEN_ENDPOINT: &str =
    "https://login.microsoftonline.com/common/oauth2/v2.0/token";
pub const ONEDRIVE_SCOPES: &[&str] = &["Files.ReadWrite", "User.Read", "offline_access"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GraphUser {
    id: String,
    display_name: Option<String>,
    user_principal_name: Option<String>,
    mail: Option<String>,
}

pub struct OneDriveProvider {
    rclone: Arc<RcloneProcessManager>,
}

impl OneDriveProvider {
    pub fn new(rclone: Arc<RcloneProcessManager>) -> Self {
        Self { rclone }
    }
}

#[async_trait]
impl CloudProvider for OneDriveProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::OneDrive
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            provider: ProviderKind::OneDrive,
            display_name: "Microsoft OneDrive",
            supports_oauth_pkce: true,
            supports_resumable_upload: true,
            supports_delta_sync: true,
            supports_reliable_mod_time: true,
            supports_content_hash: true,
            supports_bidirectional_sync: true,
            limitations: vec![
                "Microsoft Graph API rate limits (429 Retry-After) apply during large enumerations."
                    .to_string(),
            ],
        }
    }

    async fn validate_connection(&self, secret_payload: &str) -> AppResult<AccountValidation> {
        let bundle: OAuthTokenBundle = serde_json::from_str(secret_payload)
            .map_err(|e| AppError::Provider(format!("Invalid OneDrive token payload: {e}")))?;

        let client = reqwest::Client::new();
        let resp = client
            .get("https://graph.microsoft.com/v1.0/me")
            .bearer_auth(&bundle.access_token)
            .send()
            .await
            .map_err(|e| AppError::Provider(format!("Microsoft Graph request failed: {e}")))?;

        if resp.status().is_success() {
            let user: GraphUser = resp.json().await.map_err(|e| {
                AppError::Provider(format!("Invalid Microsoft Graph response: {e}"))
            })?;

            let identifier = user.mail.or(user.user_principal_name).unwrap_or(user.id);
            let display = user.display_name.unwrap_or_else(|| identifier.clone());

            return Ok(AccountValidation {
                valid: true,
                account_identifier: identifier,
                display_name: display,
                message: None,
            });
        }

        // Fallback: validate directly via Rclone's OneDrive backend.
        match self.list_items(secret_payload, "/", None).await {
            Ok(_) => Ok(AccountValidation {
                valid: true,
                account_identifier: "onedrive-oauth".to_string(),
                display_name: "Microsoft OneDrive".to_string(),
                message: None,
            }),
            Err(err) => Ok(AccountValidation {
                valid: false,
                account_identifier: String::new(),
                display_name: String::new(),
                message: Some(format!(
                    "OneDrive validation failed (HTTP {}): {}",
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
            .map_err(|e| AppError::Provider(format!("Invalid OneDrive token payload: {e}")))?;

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
        let client_secret_line = bundle
            .client_secret
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("client_secret = {s}\n"))
            .unwrap_or_default();

        Ok(format!(
            "[{remote_name}]\ntype = onedrive\n{client_id_line}{client_secret_line}token = {rclone_token}\ndrive_type = personal\n"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_onedrive_rclone_section() {
        let provider = OneDriveProvider::new(Arc::new(RcloneProcessManager::discover()));
        let payload = serde_json::to_string(&OAuthTokenBundle {
            access_token: "acc-123".to_string(),
            refresh_token: Some("ref-456".to_string()),
            expires_at: None,
            token_type: Some("Bearer".to_string()),
            client_id: "ms-client-id".to_string(),
            client_secret: None,
        })
        .unwrap();

        let section = provider
            .build_rclone_remote_section("od_remote", &payload)
            .unwrap();
        assert!(section.contains("[od_remote]"));
        assert!(section.contains("type = onedrive"));
        assert!(section.contains("ms-client-id"));
    }
}
