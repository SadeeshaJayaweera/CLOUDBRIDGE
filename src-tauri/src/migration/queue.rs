use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use serde::Serialize;
use tokio::sync::{watch, Semaphore};
use uuid::Uuid;

use crate::db::{DatabaseManager, TransferItemRecord, TransferRecord};
use crate::error::{AppError, AppResult};
use crate::migration::executor::{ExecuteCopyParams, MigrationExecutor};
use crate::migration::{MigrationConflictPolicy, MigrationPlanPreview, MigrationPlanRequest};
use crate::security::redact_sensitive;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgressSnapshot {
    pub transfer_id: String,
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub speed_bytes_per_sec: f64,
    pub eta_seconds: Option<u64>,
    pub percentage: f64,
}

#[derive(Debug, serde::Deserialize)]
struct RcloneJsonLogLine {
    stats: Option<RcloneStatsPayload>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct RcloneStatsPayload {
    bytes: Option<u64>,
    total_bytes: Option<u64>,
    speed: Option<f64>,
    eta: Option<u64>,
}

pub fn parse_rclone_progress_line(
    transfer_id: &str,
    line: &str,
) -> Option<TransferProgressSnapshot> {
    let parsed: RcloneJsonLogLine = serde_json::from_str(line).ok()?;
    let stats = parsed.stats?;
    let bytes = stats.bytes.unwrap_or(0);
    let total = stats.total_bytes.unwrap_or(0);
    let percentage = if total > 0 {
        ((bytes as f64 / total as f64) * 100.0).min(100.0)
    } else {
        0.0
    };
    Some(TransferProgressSnapshot {
        transfer_id: transfer_id.to_string(),
        bytes_transferred: bytes,
        total_bytes: total,
        speed_bytes_per_sec: stats.speed.unwrap_or(0.0),
        eta_seconds: stats.eta,
        percentage,
    })
}

pub struct TransferQueue {
    db: Arc<DatabaseManager>,
    executor: Arc<MigrationExecutor>,
    semaphore: Arc<Semaphore>,
    active_cancellations: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
}

impl TransferQueue {
    pub fn new(
        db: Arc<DatabaseManager>,
        executor: Arc<MigrationExecutor>,
        max_concurrent_jobs: usize,
    ) -> Self {
        Self {
            db,
            executor,
            semaphore: Arc::new(Semaphore::new(max_concurrent_jobs.clamp(1, 4))),
            active_cancellations: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn recover_on_startup(&self) -> AppResult<usize> {
        let count = self.db.mark_interrupted_transfers_paused()?;
        if count > 0 {
            let _ = self.db.record_activity(
                "transfer",
                "recovery",
                &format!("Marked {count} interrupted transfer(s) as paused for safe recovery"),
                "warning",
            );
        }
        Ok(count)
    }

    pub fn enqueue(
        &self,
        request: &MigrationPlanRequest,
        preview: &MigrationPlanPreview,
    ) -> AppResult<TransferRecord> {
        let transfer_id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let policy_str = match request.conflict_policy {
            MigrationConflictPolicy::Skip => "skip",
            MigrationConflictPolicy::Replace => "replace",
            MigrationConflictPolicy::KeepBoth => "keep_both",
        };

        let record = TransferRecord {
            id: transfer_id.clone(),
            source_account_id: request.source_account_id.clone(),
            destination_account_id: request.destination_account_id.clone(),
            source_path: request.source_path.clone(),
            destination_path: request.destination_path.clone(),
            conflict_policy: policy_str.to_string(),
            status: "queued".to_string(),
            total_files: preview.total_files as i64,
            completed_files: 0,
            failed_files: 0,
            total_bytes: preview.total_bytes as i64,
            transferred_bytes: 0,
            error_message: None,
            created_at: now.clone(),
            updated_at: now.clone(),
            completed_at: None,
        };

        let items: Vec<TransferItemRecord> = preview
            .items
            .iter()
            .map(|item| TransferItemRecord {
                id: Uuid::new_v4().to_string(),
                transfer_id: transfer_id.clone(),
                relative_path: item.relative_path.clone(),
                size_bytes: item.size_bytes as i64,
                transferred_bytes: 0,
                status: "pending".to_string(),
                checksum_verified: false,
                retry_count: 0,
                error_message: None,
                updated_at: now.clone(),
            })
            .collect();

        self.db.create_transfer_with_items(&record, &items)?;
        self.spawn_job(record.clone(), request.conflict_policy);
        Ok(record)
    }

    pub fn resume_transfer(&self, transfer_id: &str) -> AppResult<TransferRecord> {
        let record = self.db.get_transfer(transfer_id)?;
        if !matches!(record.status.as_str(), "paused" | "failed" | "partial") {
            return Err(AppError::Validation(format!(
                "Transfer cannot be resumed from status '{}'",
                record.status
            )));
        }
        let policy = match record.conflict_policy.as_str() {
            "replace" => MigrationConflictPolicy::Replace,
            "keep_both" => MigrationConflictPolicy::KeepBoth,
            _ => MigrationConflictPolicy::Skip,
        };
        self.db.update_transfer_status(
            transfer_id,
            "queued",
            record.completed_files,
            record.failed_files,
            record.transferred_bytes,
            None,
        )?;
        let updated = self.db.get_transfer(transfer_id)?;
        self.spawn_job(updated.clone(), policy);
        Ok(updated)
    }

    pub fn pause_transfer(&self, transfer_id: &str) -> AppResult<()> {
        self.signal_stop(transfer_id, "paused")
    }

    pub fn cancel_transfer(&self, transfer_id: &str) -> AppResult<()> {
        self.signal_stop(transfer_id, "cancelled")
    }

    fn signal_stop(&self, transfer_id: &str, target_status: &str) -> AppResult<()> {
        let sender = {
            let guard = self
                .active_cancellations
                .lock()
                .map_err(|_| AppError::Internal("Cancellation map poisoned".to_string()))?;
            guard.get(transfer_id).cloned()
        };
        if let Some(tx) = sender {
            let _ = tx.send(true);
        }
        let current = self.db.get_transfer(transfer_id)?;
        self.db.update_transfer_status(
            transfer_id,
            target_status,
            current.completed_files,
            current.failed_files,
            current.transferred_bytes,
            None,
        )?;
        Ok(())
    }

    fn spawn_job(&self, record: TransferRecord, policy: MigrationConflictPolicy) {
        let db = Arc::clone(&self.db);
        let executor = Arc::clone(&self.executor);
        let semaphore = Arc::clone(&self.semaphore);
        let cancellations = Arc::clone(&self.active_cancellations);

        let (cancel_tx, cancel_rx) = watch::channel(false);
        if let Ok(mut guard) = cancellations.lock() {
            guard.insert(record.id.clone(), cancel_tx);
        }

        tokio::spawn(async move {
            let _permit = match semaphore.acquire_owned().await {
                Ok(p) => p,
                Err(_) => return,
            };

            let _ = db.update_transfer_status(
                &record.id,
                "running",
                record.completed_files,
                record.failed_files,
                record.transferred_bytes,
                None,
            );

            let transfer_id = record.id.clone();
            let db_progress = Arc::clone(&db);
            let mut last_bytes = record.transferred_bytes;

            let result = executor
                .execute_copy(
                    ExecuteCopyParams {
                        source_account_id: &record.source_account_id,
                        source_path: &record.source_path,
                        destination_account_id: &record.destination_account_id,
                        destination_path: &record.destination_path,
                        conflict_policy: policy,
                        concurrency: 4,
                    },
                    cancel_rx,
                    |line| {
                        if let Some(snap) = parse_rclone_progress_line(&transfer_id, line) {
                            last_bytes = snap.bytes_transferred as i64;
                            let _ = db_progress.update_transfer_status(
                                &transfer_id,
                                "running",
                                record.completed_files,
                                record.failed_files,
                                last_bytes,
                                None,
                            );
                        }
                    },
                )
                .await;

            if let Ok(mut guard) = cancellations.lock() {
                guard.remove(&record.id);
            }

            let current_status = db
                .get_transfer(&record.id)
                .map(|t| t.status)
                .unwrap_or_default();

            if matches!(current_status.as_str(), "paused" | "cancelled") {
                return;
            }

            match result {
                Ok(()) => {
                    let _ = db.update_transfer_status(
                        &record.id,
                        "completed",
                        record.total_files,
                        0,
                        record.total_bytes.max(last_bytes),
                        None,
                    );
                    let _ = db.record_activity(
                        "transfer",
                        "completed",
                        &format!("Completed migration {}", record.id),
                        "info",
                    );
                }
                Err(err) => {
                    let safe_err = redact_sensitive(&err.to_string());
                    let _ = db.update_transfer_status(
                        &record.id,
                        "failed",
                        record.completed_files,
                        record.total_files.saturating_sub(record.completed_files),
                        last_bytes,
                        Some(&safe_err),
                    );
                    let _ = db.record_activity(
                        "transfer",
                        "failed",
                        &format!("Migration {} failed: {}", record.id, safe_err),
                        "error",
                    );
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rclone_json_stats_line() {
        let line = r#"{"level":"info","msg":"stats","stats":{"bytes":512,"totalBytes":1024,"speed":256.0,"eta":2}}"#;
        let snap = parse_rclone_progress_line("tx-1", line).expect("should parse stats");
        assert_eq!(snap.bytes_transferred, 512);
        assert_eq!(snap.total_bytes, 1024);
        assert_eq!(snap.percentage, 50.0);
        assert_eq!(snap.eta_seconds, Some(2));
    }
}
