use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::providers::rclone_ops::{rclone_create_folder, rclone_get_metadata, rclone_list_items};
use crate::providers::{
    AccountValidation, CloudItem, CloudProvider, ListPage, ProviderCapabilities, ProviderKind,
};
use crate::rclone::RcloneProcessManager;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MegaCredentialBundle {
    pub email: String,
    pub obscured_password: String,
    #[serde(default)]
    pub two_factor_code: Option<String>,
}

pub struct MegaProvider {
    rclone: Arc<RcloneProcessManager>,
}

impl MegaProvider {
    pub fn new(rclone: Arc<RcloneProcessManager>) -> Self {
        Self { rclone }
    }
}

#[async_trait]
impl CloudProvider for MegaProvider {
    fn kind(&self) -> ProviderKind {
        ProviderKind::Mega
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities {
            provider: ProviderKind::Mega,
            display_name: "MEGA",
            supports_oauth_pkce: false,
            supports_resumable_upload: false,
            supports_delta_sync: false,
            supports_reliable_mod_time: false,
            supports_content_hash: false,
            supports_bidirectional_sync: false,
            limitations: vec![
                "MEGA does not provide OAuth 2.0; credentials are obscured and stored in the OS keyring."
                    .to_string(),
                "MEGA does not expose universal content hashes (MD5/SHA256) or reliable modification timestamps across all operations."
                    .to_string(),
                "Bidirectional synchronization is disabled for MEGA until verified conflict-safe metadata is available."
                    .to_string(),
            ],
        }
    }

    async fn validate_connection(&self, secret_payload: &str) -> AppResult<AccountValidation> {
        let bundle: MegaCredentialBundle = serde_json::from_str(secret_payload)
            .map_err(|e| AppError::Provider(format!("Invalid MEGA credential payload: {e}")))?;

        match self.list_items(secret_payload, "/", None).await {
            Ok(_) => Ok(AccountValidation {
                valid: true,
                account_identifier: bundle.email.clone(),
                display_name: bundle.email,
                message: None,
            }),
            Err(err) => Ok(AccountValidation {
                valid: false,
                account_identifier: bundle.email,
                display_name: String::new(),
                message: Some(err.to_string()),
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
        let bundle: MegaCredentialBundle = serde_json::from_str(secret_payload)
            .map_err(|e| AppError::Provider(format!("Invalid MEGA credential payload: {e}")))?;

        if bundle.email.trim().is_empty() || bundle.obscured_password.trim().is_empty() {
            return Err(AppError::Validation(
                "MEGA email and password are required".to_string(),
            ));
        }

        let two_fa_line = bundle
            .two_factor_code
            .as_deref()
            .filter(|c| !c.trim().is_empty())
            .map(|c| format!("2fa = {}\n", c.trim()))
            .unwrap_or_default();

        Ok(format!(
            "[{remote_name}]\ntype = mega\nuser = {}\npass = {}\n{two_fa_line}",
            bundle.email.trim(),
            bundle.obscured_password.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_mega_rclone_section_and_reports_limitations() {
        let provider = MegaProvider::new(Arc::new(RcloneProcessManager::discover()));
        let caps = provider.capabilities();
        assert!(!caps.supports_bidirectional_sync);
        assert!(!caps.supports_content_hash);
        assert!(!caps.limitations.is_empty());

        let payload = serde_json::to_string(&MegaCredentialBundle {
            email: "user@example.com".to_string(),
            obscured_password: "obscured-value".to_string(),
            two_factor_code: None,
        })
        .unwrap();

        let section = provider
            .build_rclone_remote_section("mega_remote", &payload)
            .unwrap();
        assert!(section.contains("[mega_remote]"));
        assert!(section.contains("type = mega"));
        assert!(section.contains("user = user@example.com"));
    }
}
