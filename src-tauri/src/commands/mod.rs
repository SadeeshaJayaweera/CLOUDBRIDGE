use std::sync::Arc;

use serde::Serialize;
use tauri::State;

use crate::db::{ActivityLogEntry, DashboardSummary, DatabaseManager};
use crate::error::AppResult;
use crate::rclone::{RcloneProcessManager, RcloneStatus};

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
pub fn get_dashboard_summary(db: State<'_, DatabaseManager>) -> AppResult<DashboardSummary> {
    db.get_dashboard_summary()
}

#[tauri::command]
pub fn list_activity_logs(
    db: State<'_, DatabaseManager>,
    limit: Option<i64>,
) -> AppResult<Vec<ActivityLogEntry>> {
    db.list_activity_logs(limit.unwrap_or(25))
}

#[tauri::command]
pub fn get_setting(db: State<'_, DatabaseManager>, key: String) -> AppResult<Option<String>> {
    db.get_setting(&key)
}

#[tauri::command]
pub fn set_setting(db: State<'_, DatabaseManager>, key: String, value: String) -> AppResult<()> {
    db.set_setting(&key, &value)
}

#[tauri::command]
pub async fn check_rclone_status(
    rclone: State<'_, Arc<RcloneProcessManager>>,
) -> AppResult<RcloneStatus> {
    rclone.verify_version().await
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
