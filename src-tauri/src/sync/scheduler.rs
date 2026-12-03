use std::sync::Arc;
use std::time::Duration;

use tokio::time::interval;

use crate::sync::SyncManager;

pub struct SyncScheduler;

impl SyncScheduler {
    /// Starts a lightweight local background scheduler that periodically checks enabled
    /// sync profiles with a configured schedule and runs them safely.
    pub fn start(sync_manager: Arc<SyncManager>) {
        tauri::async_runtime::spawn(async move {
            let mut ticker = interval(Duration::from_secs(60));
            // Skip immediate first tick on app startup.
            ticker.tick().await;
            loop {
                ticker.tick().await;
                if let Ok(profiles) = sync_manager.list_profiles() {
                    for profile in profiles {
                        if profile.enabled && profile.schedule_cron.is_some() {
                            let _ = sync_manager.run_one_way_sync(&profile.id).await;
                        }
                    }
                }
            }
        });
    }
}
