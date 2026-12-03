pub mod commands;
pub mod db;
pub mod error;
pub mod providers;
pub mod rclone;
pub mod security;

use tauri::Manager;
use tracing_subscriber::{fmt, EnvFilter};

use crate::db::DatabaseManager;
use crate::rclone::RcloneProcessManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = fmt().with_env_filter(filter).try_init();

    tauri::Builder::default()
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            let db_path = app_data_dir.join("cloudbridge.db");
            let db = DatabaseManager::open(&db_path)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)?;
            let _ = db.record_activity(
                "system",
                "startup",
                "CloudBridge local database initialized",
                "info",
            );
            app.manage(db);
            app.manage(RcloneProcessManager::discover());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_info,
            commands::get_dashboard_summary,
            commands::list_activity_logs,
            commands::get_setting,
            commands::set_setting,
            commands::check_rclone_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running CloudBridge Tauri application");
}
