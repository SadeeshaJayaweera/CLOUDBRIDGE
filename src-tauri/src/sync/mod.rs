pub mod change_detector;
pub mod conflict_resolver;
pub mod scheduler;

use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use uuid::Uuid;

use crate::core::cloud_explorer::normalize_cloud_path;
use crate::db::{
    ConflictRecord, DatabaseManager, SyncBaselineEntry, SyncProfileRecord, SyncRunRecord,
};
use crate::error::{AppError, AppResult};
use crate::migration::executor::{ExecuteCopyParams, MigrationExecutor};
use crate::migration::MigrationConflictPolicy;
use crate::providers::rclone_ops::rclone_list_recursive;
use crate::providers::{CloudItem, ProviderKind, ProviderRegistry};
use crate::rclone::RcloneProcessManager;
use crate::security::{redact_sensitive, CredentialManager};
use crate::sync::change_detector::{detect_changes, ChangeKind, DetectedChange};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncMode {
    OneWay,
    Incremental,
    Bidirectional,
}

impl SyncMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OneWay => "one_way",
            Self::Incremental => "incremental",
            Self::Bidirectional => "bidirectional",
        }
    }

    pub fn parse(value: &str) -> AppResult<Self> {
        match value {
            "one_way" => Ok(Self::OneWay),
            "incremental" => Ok(Self::Incremental),
            "bidirectional" => Ok(Self::Bidirectional),
            other => Err(AppError::Validation(format!("Invalid sync mode: {other}"))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncConflictPolicy {
    KeepSource,
    KeepDestination,
    KeepBoth,
    AskUser,
}

impl SyncConflictPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KeepSource => "keep_source",
            Self::KeepDestination => "keep_destination",
            Self::KeepBoth => "keep_both",
            Self::AskUser => "ask_user",
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateSyncProfileRequest {
    pub name: String,
    pub source_account_id: String,
    pub destination_account_id: String,
    pub source_path: String,
    pub destination_path: String,
    pub mode: SyncMode,
    pub conflict_policy: Option<SyncConflictPolicy>,
    pub schedule_cron: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDryRunPreview {
    pub profile_id: String,
    pub changes: Vec<DetectedChange>,
    pub new_count: usize,
    pub modified_count: usize,
    pub deleted_count: usize,
    pub conflict_count: usize,
    pub deletion_protection_notice: String,
}

pub struct SyncManager {
    db: Arc<DatabaseManager>,
    credentials: Arc<CredentialManager>,
    registry: Arc<ProviderRegistry>,
    executor: Arc<MigrationExecutor>,
    rclone: Arc<RcloneProcessManager>,
}

impl SyncManager {
    pub fn new(
        db: Arc<DatabaseManager>,
        credentials: Arc<CredentialManager>,
        registry: Arc<ProviderRegistry>,
        executor: Arc<MigrationExecutor>,
        rclone: Arc<RcloneProcessManager>,
    ) -> Self {
        Self {
            db,
            credentials,
            registry,
            executor,
            rclone,
        }
    }

    /// Validates provider capabilities before creating a sync profile.
    /// Bidirectional sync is rejected if either provider lacks reliable timestamps/hashes.
    pub fn create_profile(&self, req: CreateSyncProfileRequest) -> AppResult<SyncProfileRecord> {
        if req.name.trim().is_empty() {
            return Err(AppError::Validation(
                "Sync profile name is required".to_string(),
            ));
        }

        let src_acct = self.db.get_account(&req.source_account_id)?;
        let dst_acct = self.db.get_account(&req.destination_account_id)?;
        let src_caps = self
            .registry
            .get(ProviderKind::parse(&src_acct.provider)?)?
            .capabilities();
        let dst_caps = self
            .registry
            .get(ProviderKind::parse(&dst_acct.provider)?)?
            .capabilities();

        if req.mode == SyncMode::Bidirectional
            && (!src_caps.supports_bidirectional_sync || !dst_caps.supports_bidirectional_sync)
        {
            return Err(AppError::NotSupported(format!(
                "Bidirectional sync is disabled between {} and {} because reliable timestamps/hashes are not guaranteed.",
                src_caps.display_name, dst_caps.display_name
            )));
        }

        let now = Utc::now().to_rfc3339();
        let policy = req.conflict_policy.unwrap_or(SyncConflictPolicy::KeepBoth);
        let profile = SyncProfileRecord {
            id: Uuid::new_v4().to_string(),
            name: req.name.trim().to_string(),
            source_account_id: req.source_account_id,
            destination_account_id: req.destination_account_id,
            source_path: normalize_cloud_path(&req.source_path)?,
            destination_path: normalize_cloud_path(&req.destination_path)?,
            mode: req.mode.as_str().to_string(),
            conflict_policy: policy.as_str().to_string(),
            schedule_cron: req.schedule_cron,
            enabled: true,
            last_run_at: None,
            created_at: now.clone(),
            updated_at: now,
        };

        self.db.upsert_sync_profile(&profile)?;
        let _ = self.db.record_activity(
            "sync",
            "profile_created",
            &format!("Created {} sync profile '{}'", profile.mode, profile.name),
            "info",
        );
        Ok(profile)
    }

    pub fn list_profiles(&self) -> AppResult<Vec<SyncProfileRecord>> {
        self.db.list_sync_profiles()
    }

    pub fn set_enabled(&self, profile_id: &str, enabled: bool) -> AppResult<()> {
        self.db.set_sync_profile_enabled(profile_id, enabled)
    }

    /// Performs a non-destructive dry-run diff against the persisted `sync_baselines`.
    pub async fn preview_sync(&self, profile_id: &str) -> AppResult<SyncDryRunPreview> {
        let profile = self.db.get_sync_profile(profile_id)?;
        let src_acct = self.db.get_account(&profile.source_account_id)?;
        let dst_acct = self.db.get_account(&profile.destination_account_id)?;

        let src_provider = self
            .registry
            .get(ProviderKind::parse(&src_acct.provider)?)?;
        let dst_provider = self
            .registry
            .get(ProviderKind::parse(&dst_acct.provider)?)?;
        let timestamps_reliable = src_provider.capabilities().supports_reliable_mod_time
            && dst_provider.capabilities().supports_reliable_mod_time;

        let src_secret = self.credentials.load_secret(&src_acct.credential_ref)?;
        let dst_secret = self.credentials.load_secret(&dst_acct.credential_ref)?;
        let src_section = src_provider.build_rclone_remote_section("cb_src", &src_secret)?;
        let dst_section = dst_provider.build_rclone_remote_section("cb_dst", &dst_secret)?;

        let src_page =
            rclone_list_recursive(&self.rclone, &src_section, "cb_src", &profile.source_path)
                .await?;
        let dst_page = rclone_list_recursive(
            &self.rclone,
            &dst_section,
            "cb_dst",
            &profile.destination_path,
        )
        .await?;

        let baseline = self.db.list_sync_baseline(&profile.id)?;
        let changes = detect_changes(
            &baseline,
            &src_page.items,
            &dst_page.items,
            timestamps_reliable,
        );

        let new_count = changes
            .iter()
            .filter(|c| {
                matches!(
                    c.kind,
                    ChangeKind::NewAtSource | ChangeKind::NewAtDestination
                )
            })
            .count();
        let modified_count = changes
            .iter()
            .filter(|c| {
                matches!(
                    c.kind,
                    ChangeKind::ModifiedAtSource | ChangeKind::ModifiedAtDestination
                )
            })
            .count();
        let deleted_count = changes
            .iter()
            .filter(|c| {
                matches!(
                    c.kind,
                    ChangeKind::DeletedAtSource | ChangeKind::DeletedAtDestination
                )
            })
            .count();
        let conflict_count = changes
            .iter()
            .filter(|c| c.kind == ChangeKind::Conflict)
            .count();

        Ok(SyncDryRunPreview {
            profile_id: profile.id,
            changes,
            new_count,
            modified_count,
            deleted_count,
            conflict_count,
            deletion_protection_notice:
                "Deletions are never silently propagated. Ambiguous conflicts default to Keep Both."
                    .to_string(),
        })
    }

    /// Executes a non-destructive one-way/incremental sync using `ChangeDetector`
    /// and updates `conflicts` and `sync_baselines`.
    pub async fn run_one_way_sync(&self, profile_id: &str) -> AppResult<SyncRunRecord> {
        let mut profile = self.db.get_sync_profile(profile_id)?;
        let run_id = Uuid::new_v4().to_string();
        let started_at = Utc::now().to_rfc3339();

        let mut run = SyncRunRecord {
            id: run_id.clone(),
            profile_id: profile.id.clone(),
            status: "running".to_string(),
            files_added: 0,
            files_updated: 0,
            conflicts_detected: 0,
            error_message: None,
            started_at,
            completed_at: None,
        };
        self.db.record_sync_run(&run)?;

        if let Ok(preview) = self.preview_sync(profile_id).await {
            run.files_added = preview.new_count as i64;
            run.files_updated = preview.modified_count as i64;
            run.conflicts_detected = preview.conflict_count as i64;
            for change in preview.changes {
                if change.kind == ChangeKind::Conflict {
                    let _ = self.db.insert_conflict(&ConflictRecord {
                        id: Uuid::new_v4().to_string(),
                        profile_id: profile.id.clone(),
                        sync_run_id: Some(run_id.clone()),
                        relative_path: change.relative_path,
                        reason: change.reason,
                        resolution_status: "pending".to_string(),
                        created_at: Utc::now().to_rfc3339(),
                        resolved_at: None,
                    });
                }
            }
        }

        let copy_policy = match profile.conflict_policy.as_str() {
            "keep_source" => MigrationConflictPolicy::Replace,
            "keep_destination" => MigrationConflictPolicy::Skip,
            _ => MigrationConflictPolicy::KeepBoth,
        };

        let (_tx, cancel_rx) = watch::channel(false);
        let copy_res = self
            .executor
            .execute_copy(
                ExecuteCopyParams {
                    source_account_id: &profile.source_account_id,
                    source_path: &profile.source_path,
                    destination_account_id: &profile.destination_account_id,
                    destination_path: &profile.destination_path,
                    conflict_policy: copy_policy,
                    concurrency: 4,
                },
                cancel_rx,
                |_| {},
            )
            .await;

        match copy_res {
            Ok(()) => {
                let src_acct = self.db.get_account(&profile.source_account_id)?;
                let src_provider = self
                    .registry
                    .get(ProviderKind::parse(&src_acct.provider)?)?;
                let src_secret = self.credentials.load_secret(&src_acct.credential_ref)?;
                let src_section =
                    src_provider.build_rclone_remote_section("cb_src", &src_secret)?;
                if let Ok(page) = rclone_list_recursive(
                    &self.rclone,
                    &src_section,
                    "cb_src",
                    &profile.source_path,
                )
                .await
                {
                    let baseline = items_to_baseline(&profile.id, &page.items);
                    if run.files_added == 0 {
                        run.files_added = baseline.len() as i64;
                    }
                    let _ = self.db.replace_sync_baseline(&profile.id, &baseline);
                }
                let now = Utc::now().to_rfc3339();
                run.status = "completed".to_string();
                run.completed_at = Some(now.clone());
                profile.last_run_at = Some(now.clone());
                profile.updated_at = now;
                let _ = self.db.upsert_sync_profile(&profile);
                self.db.record_sync_run(&run)?;
                Ok(run)
            }
            Err(err) => {
                let safe_err = redact_sensitive(&err.to_string());
                run.status = "failed".to_string();
                run.error_message = Some(safe_err);
                run.completed_at = Some(Utc::now().to_rfc3339());
                self.db.record_sync_run(&run)?;
                Err(err)
            }
        }
    }
}

pub fn items_to_baseline(profile_id: &str, items: &[CloudItem]) -> Vec<SyncBaselineEntry> {
    let now = Utc::now().to_rfc3339();
    items
        .iter()
        .filter(|i| !i.is_dir)
        .map(|item| SyncBaselineEntry {
            id: Uuid::new_v4().to_string(),
            profile_id: profile_id.to_string(),
            relative_path: item.path.clone(),
            size_bytes: item.size as i64,
            source_modified_at: item.modified_at.clone(),
            destination_modified_at: item.modified_at.clone(),
            source_hash: item.hash.clone(),
            destination_hash: item.hash.clone(),
            updated_at: now.clone(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::account_manager::AccountManager;
    use crate::providers::mega::MegaProvider;
    use crate::providers::onedrive::OneDriveProvider;
    use crate::providers::AccountValidation;
    use crate::rclone::RcloneProcessManager;
    use crate::security::InMemoryCredentialBackend;
    use tempfile::TempDir;

    #[test]
    fn blocks_bidirectional_sync_for_mega_provider() {
        let dir = TempDir::new().unwrap();
        let db = Arc::new(DatabaseManager::open(&dir.path().join("cb.db")).unwrap());
        let creds = Arc::new(CredentialManager::with_backend(Arc::new(
            InMemoryCredentialBackend::default(),
        )));
        let rclone = Arc::new(RcloneProcessManager::discover());
        let mut reg = ProviderRegistry::new();
        reg.register(Arc::new(OneDriveProvider::new(Arc::clone(&rclone))));
        reg.register(Arc::new(MegaProvider::new(Arc::clone(&rclone))));
        let registry = Arc::new(reg);

        let accts = AccountManager::new(
            Arc::clone(&db),
            Arc::clone(&creds),
            Arc::clone(&registry),
            Arc::clone(&rclone),
        );
        let od = accts
            .save_validated_account(
                ProviderKind::OneDrive,
                AccountValidation {
                    valid: true,
                    account_identifier: "od@example.com".to_string(),
                    display_name: "OD".to_string(),
                    message: None,
                },
                r#"{"accessToken":"tok","clientId":"cid"}"#,
            )
            .unwrap();
        let mega = accts
            .save_validated_account(
                ProviderKind::Mega,
                AccountValidation {
                    valid: true,
                    account_identifier: "mega@example.com".to_string(),
                    display_name: "MEGA".to_string(),
                    message: None,
                },
                r#"{"email":"mega@example.com","obscuredPassword":"obs"}"#,
            )
            .unwrap();

        let executor = Arc::new(MigrationExecutor::new(
            Arc::clone(&db),
            Arc::clone(&creds),
            Arc::clone(&registry),
            Arc::clone(&rclone),
        ));
        let sync_mgr = SyncManager::new(db, creds, registry, executor, rclone);

        let res = sync_mgr.create_profile(CreateSyncProfileRequest {
            name: "Unsafe Bi-Sync".to_string(),
            source_account_id: od.id.clone(),
            destination_account_id: mega.id.clone(),
            source_path: "/".to_string(),
            destination_path: "/".to_string(),
            mode: SyncMode::Bidirectional,
            conflict_policy: None,
            schedule_cron: None,
        });
        assert!(
            res.is_err(),
            "bidirectional sync with MEGA must be rejected"
        );

        let ok_res = sync_mgr.create_profile(CreateSyncProfileRequest {
            name: "Safe One-Way".to_string(),
            source_account_id: od.id,
            destination_account_id: mega.id,
            source_path: "/".to_string(),
            destination_path: "/".to_string(),
            mode: SyncMode::OneWay,
            conflict_policy: None,
            schedule_cron: None,
        });
        assert!(ok_res.is_ok());
    }
}
