use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::core::account_manager::{load_fresh_secret, AccountManager};
use crate::core::cloud_explorer::CloudExplorer;
use crate::db::{
    AccountRecord, ActivityLogEntry, ConflictRecord, DashboardSummary, DatabaseManager,
    SyncProfileRecord, SyncRunRecord, TransferItemRecord, TransferRecord,
};
use crate::error::AppResult;
use crate::migration::queue::TransferQueue;
use crate::migration::report::{generate_migration_report, MigrationReport};
use crate::migration::verifier::{verify_transfer_integrity as run_verify, VerificationReport};
use crate::migration::{MigrationPlanPreview, MigrationPlanRequest, MigrationPlanner};
use crate::providers::oauth::OAuthTokenBundle;
use crate::providers::{CloudItem, ListPage, ProviderCapabilities, ProviderKind, ProviderRegistry};
use crate::rclone::{RcloneProcessManager, RcloneStatus};
use crate::security::{redact_sensitive, CredentialManager};
use crate::sync::conflict_resolver::ConflictResolver;
use crate::sync::{CreateSyncProfileRequest, SyncDryRunPreview, SyncManager};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
    pub tagline: &'static str,
    pub platform: &'static str,
}

#[tauri::command]
pub fn get_app_info() -> AppResult<AppInfo> {
    Ok(AppInfo {
        name: "CloudBridge",
        version: env!("CARGO_PKG_VERSION"),
        tagline: "Move your cloud. Your way.",
        platform: std::env::consts::OS,
    })
}

#[tauri::command]
pub fn get_dashboard_summary(db: State<'_, Arc<DatabaseManager>>) -> AppResult<DashboardSummary> {
    db.get_dashboard_summary()
}

#[tauri::command]
pub fn list_activity_logs(
    db: State<'_, Arc<DatabaseManager>>,
    limit: Option<i64>,
) -> AppResult<Vec<ActivityLogEntry>> {
    db.list_activity_logs(limit.unwrap_or(25))
}

#[tauri::command]
pub fn get_setting(db: State<'_, Arc<DatabaseManager>>, key: String) -> AppResult<Option<String>> {
    db.get_setting(&key)
}

#[tauri::command]
pub fn set_setting(
    db: State<'_, Arc<DatabaseManager>>,
    key: String,
    value: String,
) -> AppResult<()> {
    db.set_setting(&key, &value)
}

#[tauri::command]
pub async fn check_rclone_status(
    rclone: State<'_, Arc<RcloneProcessManager>>,
) -> AppResult<RcloneStatus> {
    rclone.verify_version().await
}

#[tauri::command]
pub fn list_provider_capabilities(
    registry: State<'_, Arc<ProviderRegistry>>,
) -> AppResult<Vec<ProviderCapabilities>> {
    Ok(registry.list_capabilities())
}

#[tauri::command]
pub fn list_accounts(accounts: State<'_, AccountManager>) -> AppResult<Vec<AccountRecord>> {
    accounts.list_accounts()
}

#[tauri::command]
pub async fn connect_oauth_account(
    accounts: State<'_, AccountManager>,
    provider: ProviderKind,
    client_id: String,
    client_secret: Option<String>,
) -> AppResult<AccountRecord> {
    accounts
        .connect_oauth_account(provider, &client_id, client_secret.as_deref())
        .await
}

#[tauri::command]
pub async fn connect_mega_account(
    accounts: State<'_, AccountManager>,
    email: String,
    password: String,
) -> AppResult<AccountRecord> {
    accounts.connect_mega_account(&email, &password).await
}

#[tauri::command]
pub async fn validate_account(
    accounts: State<'_, AccountManager>,
    account_id: String,
) -> AppResult<AccountRecord> {
    accounts.validate_account(&account_id).await
}

#[tauri::command]
pub fn disconnect_account(
    accounts: State<'_, AccountManager>,
    account_id: String,
) -> AppResult<()> {
    accounts.disconnect_account(&account_id)
}

#[tauri::command]
pub async fn browse_cloud_folder(
    explorer: State<'_, CloudExplorer>,
    account_id: String,
    folder_path: String,
    cursor: Option<String>,
) -> AppResult<ListPage> {
    explorer
        .browse_folder(&account_id, &folder_path, cursor.as_deref())
        .await
}

#[tauri::command]
pub async fn create_cloud_folder(
    explorer: State<'_, CloudExplorer>,
    account_id: String,
    folder_path: String,
) -> AppResult<CloudItem> {
    explorer.create_folder(&account_id, &folder_path).await
}

#[tauri::command]
pub async fn plan_migration(
    planner: State<'_, MigrationPlanner>,
    request: MigrationPlanRequest,
) -> AppResult<MigrationPlanPreview> {
    planner.plan_migration(request).await
}

#[tauri::command]
pub async fn start_migration(
    planner: State<'_, MigrationPlanner>,
    queue: State<'_, TransferQueue>,
    request: MigrationPlanRequest,
) -> AppResult<TransferRecord> {
    let preview = planner.plan_migration(request.clone()).await?;
    queue.enqueue(&request, &preview)
}

#[tauri::command]
pub fn list_transfers(db: State<'_, Arc<DatabaseManager>>) -> AppResult<Vec<TransferRecord>> {
    db.list_transfers()
}

#[tauri::command]
pub fn list_transfer_items(
    db: State<'_, Arc<DatabaseManager>>,
    transfer_id: String,
) -> AppResult<Vec<TransferItemRecord>> {
    db.list_transfer_items(&transfer_id)
}

#[tauri::command]
pub fn pause_transfer(queue: State<'_, TransferQueue>, transfer_id: String) -> AppResult<()> {
    queue.pause_transfer(&transfer_id)
}

#[tauri::command]
pub fn resume_transfer(
    queue: State<'_, TransferQueue>,
    transfer_id: String,
) -> AppResult<TransferRecord> {
    queue.resume_transfer(&transfer_id)
}

#[tauri::command]
pub fn cancel_transfer(queue: State<'_, TransferQueue>, transfer_id: String) -> AppResult<()> {
    queue.cancel_transfer(&transfer_id)
}

#[tauri::command]
pub async fn verify_transfer_integrity(
    db: State<'_, Arc<DatabaseManager>>,
    credentials: State<'_, Arc<crate::security::CredentialManager>>,
    registry: State<'_, Arc<ProviderRegistry>>,
    rclone: State<'_, Arc<RcloneProcessManager>>,
    transfer_id: String,
) -> AppResult<VerificationReport> {
    run_verify(&db, &credentials, &registry, &rclone, &transfer_id).await
}

#[tauri::command]
pub fn export_migration_report(
    db: State<'_, Arc<DatabaseManager>>,
    transfer_id: String,
) -> AppResult<MigrationReport> {
    generate_migration_report(&db, &transfer_id)
}

#[tauri::command]
pub fn create_sync_profile(
    sync_mgr: State<'_, Arc<SyncManager>>,
    request: CreateSyncProfileRequest,
) -> AppResult<SyncProfileRecord> {
    sync_mgr.create_profile(request)
}

#[tauri::command]
pub fn list_sync_profiles(
    sync_mgr: State<'_, Arc<SyncManager>>,
) -> AppResult<Vec<SyncProfileRecord>> {
    sync_mgr.list_profiles()
}

#[tauri::command]
pub fn set_sync_profile_enabled(
    sync_mgr: State<'_, Arc<SyncManager>>,
    profile_id: String,
    enabled: bool,
) -> AppResult<()> {
    sync_mgr.set_enabled(&profile_id, enabled)
}

#[tauri::command]
pub async fn preview_sync_profile(
    sync_mgr: State<'_, Arc<SyncManager>>,
    profile_id: String,
) -> AppResult<SyncDryRunPreview> {
    sync_mgr.preview_sync(&profile_id).await
}

#[tauri::command]
pub async fn run_sync_profile(
    sync_mgr: State<'_, Arc<SyncManager>>,
    profile_id: String,
) -> AppResult<SyncRunRecord> {
    sync_mgr.run_one_way_sync(&profile_id).await
}

#[tauri::command]
pub fn list_sync_runs(
    db: State<'_, Arc<DatabaseManager>>,
    profile_id: String,
) -> AppResult<Vec<SyncRunRecord>> {
    db.list_sync_runs(&profile_id)
}

#[tauri::command]
pub fn list_conflicts(
    resolver: State<'_, ConflictResolver>,
    only_pending: bool,
) -> AppResult<Vec<ConflictRecord>> {
    resolver.list_conflicts(only_pending)
}

#[tauri::command]
pub fn resolve_conflict(
    resolver: State<'_, ConflictResolver>,
    conflict_id: String,
    policy: String,
) -> AppResult<()> {
    resolver.resolve(&conflict_id, &policy)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountDiagnostics {
    pub account_id: String,
    pub display_name: String,
    pub provider: String,
    pub account_identifier: String,
    pub status: String,
    pub rclone_remote_valid: bool,
    pub token_present: bool,
    pub oauth_client_id_configured: bool,
    pub root_listing_ok: bool,
    pub root_listing_item_count: Option<usize>,
    pub root_listing_error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticsSnapshot {
    pub rclone: RcloneStatus,
    pub config_mode: String,
    pub accounts: Vec<AccountDiagnostics>,
    pub recent_logs: Vec<ActivityLogEntry>,
}

#[tauri::command]
pub async fn get_diagnostics(
    db: State<'_, Arc<DatabaseManager>>,
    rclone: State<'_, Arc<RcloneProcessManager>>,
    registry: State<'_, Arc<ProviderRegistry>>,
    credentials: State<'_, Arc<CredentialManager>>,
) -> AppResult<DiagnosticsSnapshot> {
    let rclone_status = rclone.verify_version().await?;
    let accounts = db.list_accounts()?;
    let mut account_diags = Vec::with_capacity(accounts.len());

    for account in accounts {
        let kind = ProviderKind::parse(&account.provider);
        let secret_res = load_fresh_secret(&db, &credentials, &account.id).await;
        let (
            token_present,
            oauth_client_id_configured,
            rclone_remote_valid,
            root_listing_ok,
            root_listing_item_count,
            root_listing_error,
        ) = match (kind, secret_res) {
            (Ok(k), Ok(secret)) => {
                let token_ok = !secret.trim().is_empty();
                let client_id_ok = match k {
                    ProviderKind::Mega => true,
                    ProviderKind::OneDrive | ProviderKind::GoogleDrive => {
                        serde_json::from_str::<OAuthTokenBundle>(&secret)
                            .map(|b| !b.client_id.trim().is_empty())
                            .unwrap_or(false)
                    }
                };
                match registry.get(k) {
                    Ok(provider) => {
                        let remote_ok = provider
                            .build_rclone_remote_section("cb_diag", &secret)
                            .is_ok();
                        match provider.list_items(&secret, "/", None).await {
                            Ok(page) => (
                                token_ok,
                                client_id_ok,
                                remote_ok,
                                true,
                                Some(page.items.len()),
                                None,
                            ),
                            Err(err) => (
                                token_ok,
                                client_id_ok,
                                remote_ok,
                                false,
                                None,
                                Some(redact_sensitive(&err.to_string())),
                            ),
                        }
                    }
                    Err(err) => (
                        token_ok,
                        client_id_ok,
                        false,
                        false,
                        None,
                        Some(redact_sensitive(&err.to_string())),
                    ),
                }
            }
            (Err(err), _) | (_, Err(err)) => (
                false,
                false,
                false,
                false,
                None,
                Some(redact_sensitive(&err.to_string())),
            ),
        };

        account_diags.push(AccountDiagnostics {
            account_id: account.id,
            display_name: account.display_name,
            provider: account.provider,
            account_identifier: account.account_identifier,
            status: account.status,
            rclone_remote_valid,
            token_present,
            oauth_client_id_configured,
            root_listing_ok,
            root_listing_item_count,
            root_listing_error,
        });
    }

    let recent_logs = db
        .list_activity_logs(50)?
        .into_iter()
        .map(|mut entry| {
            entry.message = redact_sensitive(&entry.message);
            entry
        })
        .collect();

    Ok(DiagnosticsSnapshot {
        rclone: rclone_status,
        config_mode:
            "Ephemeral per-command rclone.conf (0700 temp dir, 0600 file, zeroed & deleted on drop)"
                .to_string(),
        accounts: account_diags,
        recent_logs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_app_info_returns_expected_metadata() {
        let info = get_app_info().expect("app info should succeed");
        assert_eq!(info.name, "CloudBridge");
        assert_eq!(info.tagline, "Move your cloud. Your way.");
        assert!(!info.version.is_empty());
    }
}
