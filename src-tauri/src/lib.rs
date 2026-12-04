pub mod commands;
pub mod core;
pub mod db;
pub mod error;
pub mod migration;
pub mod providers;
pub mod rclone;
pub mod security;
pub mod sync;

use std::sync::Arc;

use tauri::Manager;
use tracing_subscriber::{fmt, EnvFilter};

use crate::core::account_manager::AccountManager;
use crate::core::cloud_explorer::CloudExplorer;
use crate::db::DatabaseManager;
use crate::migration::executor::MigrationExecutor;
use crate::migration::queue::TransferQueue;
use crate::migration::MigrationPlanner;
use crate::providers::gdrive::GoogleDriveProvider;
use crate::providers::mega::MegaProvider;
use crate::providers::onedrive::OneDriveProvider;
use crate::providers::ProviderRegistry;
use crate::rclone::RcloneProcessManager;
use crate::security::CredentialManager;
use crate::sync::conflict_resolver::ConflictResolver;
use crate::sync::scheduler::SyncScheduler;
use crate::sync::SyncManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = fmt().with_env_filter(filter).try_init();

    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("cloudbridge.db");
            let db = Arc::new(
                DatabaseManager::open(&db_path)
                    .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?,
            );
            let _ = db.record_activity(
                "system",
                "startup",
                "CloudBridge local database initialized",
                "info",
            );
            let rclone = Arc::new(RcloneProcessManager::discover());
            let mut registry = ProviderRegistry::new();
            registry.register(Arc::new(OneDriveProvider::new(Arc::clone(&rclone))));
            registry.register(Arc::new(GoogleDriveProvider::new(Arc::clone(&rclone))));
            registry.register(Arc::new(MegaProvider::new(Arc::clone(&rclone))));
            let registry = Arc::new(registry);
            let credentials = Arc::new(CredentialManager::os_default());
            let account_manager = AccountManager::new(
                Arc::clone(&db),
                Arc::clone(&credentials),
                Arc::clone(&registry),
                Arc::clone(&rclone),
            );
            let cloud_explorer = CloudExplorer::new(
                Arc::clone(&db),
                Arc::clone(&credentials),
                Arc::clone(&registry),
            );
            let migration_planner = MigrationPlanner::new(
                Arc::clone(&db),
                Arc::clone(&credentials),
                Arc::clone(&registry),
                Arc::clone(&rclone),
            );
            let migration_executor = Arc::new(MigrationExecutor::new(
                Arc::clone(&db),
                Arc::clone(&credentials),
                Arc::clone(&registry),
                Arc::clone(&rclone),
            ));
            let transfer_queue = TransferQueue::with_app_handle(
                Arc::clone(&db),
                Arc::clone(&migration_executor),
                2,
                app.handle().clone(),
            );
            let _ = transfer_queue.recover_on_startup();

            let sync_manager = Arc::new(SyncManager::new(
                Arc::clone(&db),
                Arc::clone(&credentials),
                Arc::clone(&registry),
                Arc::clone(&migration_executor),
                Arc::clone(&rclone),
            ));
            let conflict_resolver = ConflictResolver::new(Arc::clone(&db));
            SyncScheduler::start(Arc::clone(&sync_manager));

            app.manage(db);
            app.manage(rclone);
            app.manage(registry);
            app.manage(credentials);
            app.manage(account_manager);
            app.manage(cloud_explorer);
            app.manage(migration_planner);
            app.manage(transfer_queue);
            app.manage(sync_manager);
            app.manage(conflict_resolver);
            // WHY: Ensure the macOS Dock and window icon display the CloudBridge logo in dev and bundled runs.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_icon(tauri::include_image!("icons/icon.png"));
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_dashboard_summary,
            commands::list_activity_logs,
            commands::get_setting,
            commands::set_setting,
            commands::check_rclone_status,
            commands::list_provider_capabilities,
            commands::list_accounts,
            commands::connect_oauth_account,
            commands::connect_mega_account,
            commands::validate_account,
            commands::disconnect_account,
            commands::browse_cloud_folder,
            commands::create_cloud_folder,
            commands::plan_migration,
            commands::start_migration,
            commands::list_transfers,
            commands::list_transfer_items,
            commands::pause_transfer,
            commands::resume_transfer,
            commands::cancel_transfer,
            commands::verify_transfer_integrity,
            commands::export_migration_report,
            commands::create_sync_profile,
            commands::list_sync_profiles,
            commands::set_sync_profile_enabled,
            commands::preview_sync_profile,
            commands::run_sync_profile,
            commands::list_sync_runs,
            commands::list_conflicts,
            commands::resolve_conflict,
            commands::get_diagnostics,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CloudBridge Tauri application");
}
