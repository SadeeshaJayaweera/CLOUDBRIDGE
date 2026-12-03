pub mod gdrive;
pub mod mega;
pub mod oauth;
pub mod onedrive;
pub mod rclone_ops;

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    OneDrive,
    #[serde(rename = "gdrive")]
    GoogleDrive,
    Mega,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OneDrive => "onedrive",
            Self::GoogleDrive => "gdrive",
            Self::Mega => "mega",
        }
    }

    pub fn parse(value: &str) -> AppResult<Self> {
        match value.trim().to_lowercase().as_str() {
            "onedrive" => Ok(Self::OneDrive),
            "gdrive" | "google_drive" | "googledrive" => Ok(Self::GoogleDrive),
            "mega" => Ok(Self::Mega),
            other => Err(AppError::Validation(format!(
                "Unsupported cloud provider: {other}"
            ))),
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::OneDrive => "Microsoft OneDrive",
            Self::GoogleDrive => "Google Drive",
            Self::Mega => "MEGA",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCapabilities {
    pub provider: ProviderKind,
    pub display_name: &'static str,
    pub supports_oauth_pkce: bool,
    pub supports_resumable_upload: bool,
    pub supports_delta_sync: bool,
    pub supports_reliable_mod_time: bool,
    pub supports_content_hash: bool,
    pub supports_bidirectional_sync: bool,
    pub limitations: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudItem {
    pub id: String,
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified_at: Option<String>,
    pub mime_type: Option<String>,
    pub hash: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListPage {
    pub items: Vec<CloudItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountValidation {
    pub valid: bool,
    pub account_identifier: String,
    pub display_name: String,
    pub message: Option<String>,
}

#[async_trait]
pub trait CloudProvider: Send + Sync {
    fn kind(&self) -> ProviderKind;
    fn capabilities(&self) -> ProviderCapabilities;

    async fn validate_connection(&self, secret_payload: &str) -> AppResult<AccountValidation>;

    async fn list_items(
        &self,
        secret_payload: &str,
        folder_path: &str,
        cursor: Option<&str>,
    ) -> AppResult<ListPage>;

    async fn list_folders(
        &self,
        secret_payload: &str,
        folder_path: &str,
    ) -> AppResult<Vec<CloudItem>> {
        let page = self.list_items(secret_payload, folder_path, None).await?;
        Ok(page.items.into_iter().filter(|item| item.is_dir).collect())
    }

    async fn get_metadata(&self, secret_payload: &str, item_path: &str) -> AppResult<CloudItem>;

    async fn create_folder(&self, secret_payload: &str, folder_path: &str) -> AppResult<CloudItem>;

    fn build_rclone_remote_section(
        &self,
        remote_name: &str,
        secret_payload: &str,
    ) -> AppResult<String>;
}

pub struct ProviderRegistry {
    providers: HashMap<ProviderKind, Arc<dyn CloudProvider>>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProviderRegistry {
    pub fn new() -> Self {
        Self {
            providers: HashMap::new(),
        }
    }

    pub fn register(&mut self, provider: Arc<dyn CloudProvider>) {
        self.providers.insert(provider.kind(), provider);
    }

    pub fn get(&self, kind: ProviderKind) -> AppResult<Arc<dyn CloudProvider>> {
        self.providers.get(&kind).cloned().ok_or_else(|| {
            AppError::Provider(format!(
                "Provider {} is not registered",
                kind.display_name()
            ))
        })
    }

    pub fn list_capabilities(&self) -> Vec<ProviderCapabilities> {
        let mut caps: Vec<ProviderCapabilities> =
            self.providers.values().map(|p| p.capabilities()).collect();
        caps.sort_by_key(|c| c.display_name);
        caps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubProvider;

    #[async_trait]
    impl CloudProvider for StubProvider {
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
                limitations: vec![],
            }
        }

        async fn validate_connection(&self, _secret_payload: &str) -> AppResult<AccountValidation> {
            Err(AppError::NotSupported("stub".to_string()))
        }

        async fn list_items(
            &self,
            _secret_payload: &str,
            _folder_path: &str,
            _cursor: Option<&str>,
        ) -> AppResult<ListPage> {
            Err(AppError::NotSupported("stub".to_string()))
        }

        async fn get_metadata(
            &self,
            _secret_payload: &str,
            _item_path: &str,
        ) -> AppResult<CloudItem> {
            Err(AppError::NotSupported("stub".to_string()))
        }

        async fn create_folder(
            &self,
            _secret_payload: &str,
            _folder_path: &str,
        ) -> AppResult<CloudItem> {
            Err(AppError::NotSupported("stub".to_string()))
        }

        fn build_rclone_remote_section(
            &self,
            remote_name: &str,
            _secret_payload: &str,
        ) -> AppResult<String> {
            Ok(format!("[{remote_name}]\ntype = onedrive\n"))
        }
    }

    #[test]
    fn provider_kind_parses_aliases_and_rejects_unknown() {
        assert_eq!(
            ProviderKind::parse("onedrive").unwrap(),
            ProviderKind::OneDrive
        );
        assert_eq!(
            ProviderKind::parse("gdrive").unwrap(),
            ProviderKind::GoogleDrive
        );
        assert_eq!(ProviderKind::parse("MEGA").unwrap(), ProviderKind::Mega);
        assert!(ProviderKind::parse("dropbox").is_err());
    }

    #[test]
    fn registry_registers_and_resolves_providers() {
        let mut reg = ProviderRegistry::new();
        reg.register(Arc::new(StubProvider));
        assert!(reg.get(ProviderKind::OneDrive).is_ok());
        assert!(reg.get(ProviderKind::Mega).is_err());
        assert_eq!(reg.list_capabilities().len(), 1);
    }
}
