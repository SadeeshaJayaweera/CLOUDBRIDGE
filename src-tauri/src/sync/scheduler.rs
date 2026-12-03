use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Utc};
use tokio::time::interval;

use crate::sync::SyncManager;

pub struct SyncScheduler;

impl SyncScheduler {
    /// Starts a lightweight local background scheduler that periodically checks enabled
    /// sync profiles with a configured schedule and runs them when due.
    pub fn start(sync_manager: Arc<SyncManager>) {
        tauri::async_runtime::spawn(async move {
            let mut ticker = interval(Duration::from_secs(60));
            // Skip immediate first tick on app startup.
            ticker.tick().await;
            loop {
                ticker.tick().await;
                let now = Utc::now();
                if let Ok(profiles) = sync_manager.list_profiles() {
                    for profile in profiles {
                        if profile.enabled
                            && is_profile_due(
                                profile.schedule_cron.as_deref(),
                                profile.last_run_at.as_deref(),
                                now,
                            )
                        {
                            let _ = sync_manager.run_one_way_sync(&profile.id).await;
                        }
                    }
                }
            }
        });
    }
}

/// Parses interval expressions (`every:15m`, `every:1h`, `every:24h`, or `*/N * * * *`)
/// and checks whether enough time has elapsed since `last_run_at`.
pub fn is_profile_due(
    schedule: Option<&str>,
    last_run_at: Option<&str>,
    now: DateTime<Utc>,
) -> bool {
    let Some(raw) = schedule.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };

    let Some(interval_secs) = parse_schedule_interval_secs(raw) else {
        return false;
    };

    let Some(last_str) = last_run_at else {
        return true;
    };
    let Ok(last) = DateTime::parse_from_rfc3339(last_str) else {
        return true;
    };
    now.signed_duration_since(last.with_timezone(&Utc))
        .num_seconds()
        >= interval_secs
}

fn parse_schedule_interval_secs(raw: &str) -> Option<i64> {
    if let Some(rest) = raw.strip_prefix("every:") {
        if let Some(mins) = rest.strip_suffix('m') {
            return mins.parse::<i64>().ok().filter(|&m| m > 0).map(|m| m * 60);
        }
        if let Some(hrs) = rest.strip_suffix('h') {
            return hrs.parse::<i64>().ok().filter(|&h| h > 0).map(|h| h * 3600);
        }
    }
    if let Some(first) = raw.split_whitespace().next() {
        if let Some(mins) = first.strip_prefix("*/") {
            return mins.parse::<i64>().ok().filter(|&m| m > 0).map(|m| m * 60);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_interval_and_cron_schedules_accurately() {
        let now = Utc::now();
        let ten_mins_ago = (now - chrono::Duration::minutes(10)).to_rfc3339();
        let twenty_mins_ago = (now - chrono::Duration::minutes(20)).to_rfc3339();

        assert!(!is_profile_due(None, None, now));
        assert!(is_profile_due(Some("every:15m"), None, now));
        assert!(!is_profile_due(Some("every:15m"), Some(&ten_mins_ago), now));
        assert!(is_profile_due(
            Some("every:15m"),
            Some(&twenty_mins_ago),
            now
        ));
        assert!(is_profile_due(
            Some("*/15 * * * *"),
            Some(&twenty_mins_ago),
            now
        ));
        assert!(!is_profile_due(Some("invalid"), None, now));
    }
}
