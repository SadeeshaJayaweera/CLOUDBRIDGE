use serde::Serialize;

use crate::error::AppResult;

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
