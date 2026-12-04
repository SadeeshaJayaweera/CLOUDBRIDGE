pub mod executor;
pub mod queue;
pub mod report;
pub mod verifier;

use std::collections::HashSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::core::account_manager::load_fresh_secret;
use crate::core::cloud_explorer::normalize_cloud_path;
use crate::db::DatabaseManager;
use crate::error::{AppError, AppResult};
use crate::providers::rclone_ops::rclone_list_recursive;
use crate::providers::{CloudItem, ProviderKind, ProviderRegistry};
use crate::rclone::RcloneProcessManager;
use crate::security::CredentialManager;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MigrationConflictPolicy {
    Skip,
    Replace,
    KeepBoth,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationPlanRequest {
    pub source_account_id: String,
    pub source_path: String,
    pub destination_account_id: String,
    pub destination_path: String,
    pub conflict_policy: MigrationConflictPolicy,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedTransferItem {
    pub name: String,
    pub relative_path: String,
    pub size_bytes: u64,
    pub exists_at_destination: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationPlanPreview {
    pub total_files: usize,
    pub total_bytes: u64,
    pub existing_destination_count: usize,
    pub conflict_policy: MigrationConflictPolicy,
    pub items: Vec<PlannedTransferItem>,
    pub warnings: Vec<String>,
    pub relay_notice: String,
}

pub struct MigrationPlanner {
    db: Arc<DatabaseManager>,
    credentials: Arc<CredentialManager>,
    registry: Arc<ProviderRegistry>,
    rclone: Arc<RcloneProcessManager>,
}

impl MigrationPlanner {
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
        }
    }

    pub async fn plan_migration(
        &self,
        req: MigrationPlanRequest,
    ) -> AppResult<MigrationPlanPreview> {
        if req.source_account_id == req.destination_account_id
            && normalize_cloud_path(&req.source_path)?
                == normalize_cloud_path(&req.destination_path)?
        {
            return Err(AppError::Validation(
                "Source and destination folder cannot be identical on the same account".to_string(),
            ));
        }

        let src_acct = self.db.get_account(&req.source_account_id)?;
        let dst_acct = self.db.get_account(&req.destination_account_id)?;

        let src_provider = self
            .registry
            .get(ProviderKind::parse(&src_acct.provider)?)?;
        let dst_provider = self
            .registry
            .get(ProviderKind::parse(&dst_acct.provider)?)?;

        // WHY: Refresh custom-client OAuth tokens before running Rclone migration planning.
        let src_secret =
            load_fresh_secret(&self.db, &self.credentials, &req.source_account_id).await?;
        let dst_secret =
            load_fresh_secret(&self.db, &self.credentials, &req.destination_account_id).await?;

        let src_path = normalize_cloud_path(&req.source_path)?;
        let dst_path = normalize_cloud_path(&req.destination_path)?;

        let src_section = src_provider.build_rclone_remote_section("cb_src", &src_secret)?;
        let dst_section = dst_provider.build_rclone_remote_section("cb_dst", &dst_secret)?;

        let src_page =
            rclone_list_recursive(&self.rclone, &src_section, "cb_src", &src_path).await?;
        let (dst_items, dst_missing) =
            match rclone_list_recursive(&self.rclone, &dst_section, "cb_dst", &dst_path).await {
                Ok(page) => (page.items, false),
                Err(err) if is_rclone_dir_not_found(&err, &dst_path) => (Vec::new(), true),
                Err(err) => return Err(err),
            };

        let mut preview = build_plan_from_items(&src_page.items, &dst_items, req.conflict_policy);
        if dst_missing {
            preview.warnings.push(format!(
                "Destination folder '{}' does not exist yet and will be created during migration.",
                dst_path
            ));
        }
        Ok(preview)
    }
}

/// Returns true only when Rclone specifically reports a missing non-root destination directory.
/// Auth, rate-limit, network, and root-folder errors must never be masked as empty.
pub fn is_rclone_dir_not_found(err: &AppError, normalized_path: &str) -> bool {
    // WHY: Root ("/") always exists on a valid remote; an error on "/" indicates auth/network/quota failure.
    if normalized_path == "/" {
        return false;
    }
    let msg = err.to_string().to_lowercase();
    msg.contains("directory not found")
}

pub fn build_plan_from_items(
    source_items: &[CloudItem],
    destination_items: &[CloudItem],
    conflict_policy: MigrationConflictPolicy,
) -> MigrationPlanPreview {
    let dest_names: HashSet<&str> = destination_items
        .iter()
        .filter(|i| !i.is_dir)
        .map(|i| i.name.as_str())
        .collect();

    let mut seen_source_names: HashSet<&str> = HashSet::new();
    let mut duplicate_names: Vec<String> = Vec::new();
    let mut planned = Vec::new();
    let mut total_bytes: u64 = 0;
    let mut existing_destination_count: usize = 0;

    for item in source_items.iter().filter(|i| !i.is_dir) {
        if !seen_source_names.insert(item.name.as_str()) {
            duplicate_names.push(item.name.clone());
        }
        let exists = dest_names.contains(item.name.as_str());
        if exists {
            existing_destination_count += 1;
        }
        total_bytes = total_bytes.saturating_add(item.size);
        planned.push(PlannedTransferItem {
            name: item.name.clone(),
            relative_path: item.path.clone(),
            size_bytes: item.size,
            exists_at_destination: exists,
        });
    }

    let mut warnings = Vec::new();
    if existing_destination_count > 0 {
        warnings.push(format!(
            "{existing_destination_count} file(s) already exist at the destination (policy: {:?}).",
            conflict_policy
        ));
    }
    if !duplicate_names.is_empty() {
        warnings.push(format!(
            "Duplicate filenames detected in source folder: {}",
            duplicate_names.join(", ")
        ));
    }

    MigrationPlanPreview {
        total_files: planned.len(),
        total_bytes,
        existing_destination_count,
        conflict_policy,
        items: planned,
        warnings,
        relay_notice: "Cross-provider transfers stream through your computer's internet connection without deleting original source files.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_item(name: &str, size: u64) -> CloudItem {
        CloudItem {
            id: name.to_string(),
            name: name.to_string(),
            path: format!("/{name}"),
            is_dir: false,
            size,
            modified_at: None,
            mime_type: None,
            hash: None,
        }
    }

    #[test]
    fn computes_file_count_bytes_and_destination_conflicts() {
        let src = vec![file_item("report.pdf", 1024), file_item("photo.jpg", 2048)];
        let dst = vec![file_item("report.pdf", 512)];

        let preview = build_plan_from_items(&src, &dst, MigrationConflictPolicy::Skip);
        assert_eq!(preview.total_files, 2);
        assert_eq!(preview.total_bytes, 3072);
        assert_eq!(preview.existing_destination_count, 1);
        assert!(!preview.warnings.is_empty());
    }
}
