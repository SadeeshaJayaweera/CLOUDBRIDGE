use std::sync::Arc;

use chrono::Utc;
use uuid::Uuid;

use crate::db::{ConflictRecord, DatabaseManager};
use crate::error::{AppError, AppResult};

pub struct ConflictResolver {
    db: Arc<DatabaseManager>,
}

impl ConflictResolver {
    pub fn new(db: Arc<DatabaseManager>) -> Self {
        Self { db }
    }

    pub fn record_conflict(
        &self,
        profile_id: &str,
        sync_run_id: Option<&str>,
        relative_path: &str,
        reason: &str,
    ) -> AppResult<ConflictRecord> {
        let record = ConflictRecord {
            id: Uuid::new_v4().to_string(),
            profile_id: profile_id.to_string(),
            sync_run_id: sync_run_id.map(String::from),
            relative_path: relative_path.to_string(),
            reason: reason.to_string(),
            resolution_status: "pending".to_string(),
            created_at: Utc::now().to_rfc3339(),
            resolved_at: None,
        };
        self.db.insert_conflict(&record)?;
        Ok(record)
    }

    pub fn list_conflicts(&self, only_pending: bool) -> AppResult<Vec<ConflictRecord>> {
        self.db.list_conflicts(only_pending)
    }

    pub fn resolve(&self, conflict_id: &str, policy: &str) -> AppResult<()> {
        let status = match policy {
            "keep_source" => "resolved_keep_source",
            "keep_destination" => "resolved_keep_destination",
            "keep_both" => "resolved_keep_both",
            "dismissed" => "dismissed",
            other => {
                return Err(AppError::Validation(format!(
                    "Invalid conflict resolution policy: {other}"
                )))
            }
        };
        self.db.resolve_conflict(conflict_id, status)?;
        let _ = self.db.record_activity(
            "sync",
            "conflict_resolved",
            &format!("Resolved conflict {conflict_id} with policy '{status}'"),
            "info",
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::account_manager::AccountManager;
    use crate::migration::executor::MigrationExecutor;
    use crate::providers::onedrive::OneDriveProvider;
    use crate::providers::{AccountValidation, ProviderKind, ProviderRegistry};
    use crate::rclone::RcloneProcessManager;
    use crate::security::{CredentialManager, InMemoryCredentialBackend};
    use crate::sync::{CreateSyncProfileRequest, SyncManager, SyncMode};
    use tempfile::TempDir;

    #[test]
    fn records_and_resolves_conflicts() {
        let dir = TempDir::new().unwrap();
        let db = Arc::new(DatabaseManager::open(&dir.path().join("cb.db")).unwrap());
        let creds = Arc::new(CredentialManager::with_backend(Arc::new(
            InMemoryCredentialBackend::default(),
        )));
        let rclone = Arc::new(RcloneProcessManager::discover());
        let mut reg = ProviderRegistry::new();
        reg.register(Arc::new(OneDriveProvider::new(Arc::clone(&rclone))));
        let registry = Arc::new(reg);
        let accts = AccountManager::new(
            Arc::clone(&db),
            Arc::clone(&creds),
            Arc::clone(&registry),
            Arc::clone(&rclone),
        );
        let a1 = accts
            .save_validated_account(
                ProviderKind::OneDrive,
                AccountValidation {
                    valid: true,
                    account_identifier: "a1@example.com".to_string(),
                    display_name: "A1".to_string(),
                    message: None,
                },
                r#"{"accessToken":"t","clientId":"c"}"#,
            )
            .unwrap();
        let executor = Arc::new(MigrationExecutor::new(
            Arc::clone(&db),
            Arc::clone(&creds),
            Arc::clone(&registry),
            Arc::clone(&rclone),
        ));
        let sync_mgr = SyncManager::new(Arc::clone(&db), creds, registry, executor, rclone);
        let profile = sync_mgr
            .create_profile(CreateSyncProfileRequest {
                name: "Test".to_string(),
                source_account_id: a1.id.clone(),
                destination_account_id: a1.id,
                source_path: "/A".to_string(),
                destination_path: "/B".to_string(),
                mode: SyncMode::OneWay,
                conflict_policy: None,
                schedule_cron: None,
            })
            .unwrap();

        let resolver = ConflictResolver::new(Arc::clone(&db));
        let c = resolver
            .record_conflict(&profile.id, None, "/doc.txt", "Both sides modified")
            .unwrap();
        assert_eq!(resolver.list_conflicts(true).unwrap().len(), 1);

        resolver.resolve(&c.id, "keep_both").unwrap();
        assert!(resolver.list_conflicts(true).unwrap().is_empty());
        assert_eq!(resolver.list_conflicts(false).unwrap().len(), 1);
    }
}
