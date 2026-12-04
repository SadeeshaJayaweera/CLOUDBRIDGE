use std::sync::Arc;

use crate::core::account_manager::load_fresh_secret;
use crate::db::DatabaseManager;
use crate::error::AppResult;
use crate::providers::{CloudItem, ListPage, ProviderKind, ProviderRegistry};
use crate::rclone::RcloneProcessManager;
use crate::security::CredentialManager;

pub struct CloudExplorer {
    db: Arc<DatabaseManager>,
    credentials: Arc<CredentialManager>,
    registry: Arc<ProviderRegistry>,
}

impl CloudExplorer {
    pub fn new(
        db: Arc<DatabaseManager>,
        credentials: Arc<CredentialManager>,
        registry: Arc<ProviderRegistry>,
    ) -> Self {
        Self {
            db,
            credentials,
            registry,
        }
    }

    pub async fn browse_folder(
        &self,
        account_id: &str,
        folder_path: &str,
        cursor: Option<&str>,
    ) -> AppResult<ListPage> {
        let normalized = normalize_cloud_path(folder_path)?;
        let account = self.db.get_account(account_id)?;
        let kind = ProviderKind::parse(&account.provider)?;
        let provider = self.registry.get(kind)?;
        // WHY: Ensure expired OAuth access tokens are refreshed and persisted before Rclone runs.
        let secret = load_fresh_secret(&self.db, &self.credentials, account_id).await?;
        provider.list_items(&secret, &normalized, cursor).await
    }

    pub async fn create_folder(&self, account_id: &str, folder_path: &str) -> AppResult<CloudItem> {
        let normalized = normalize_cloud_path(folder_path)?;
        let account = self.db.get_account(account_id)?;
        let kind = ProviderKind::parse(&account.provider)?;
        let provider = self.registry.get(kind)?;
        let secret = load_fresh_secret(&self.db, &self.credentials, account_id).await?;
        provider.create_folder(&secret, &normalized).await
    }
}

pub fn normalize_cloud_path(path: &str) -> AppResult<String> {
    RcloneProcessManager::validate_remote_path(path)?;
    let trimmed = path.trim().trim_matches('/');
    if trimmed.is_empty() {
        Ok("/".to_string())
    } else {
        Ok(format!("/{trimmed}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_paths_and_blocks_traversal() {
        assert_eq!(normalize_cloud_path("").unwrap(), "/");
        assert_eq!(
            normalize_cloud_path("/Documents/Work/").unwrap(),
            "/Documents/Work"
        );
        assert!(normalize_cloud_path("/Documents/../Secrets").is_err());
    }
}
