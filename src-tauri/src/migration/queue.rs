use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use serde::Serialize;
use tauri::Emitter;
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
    pub status: String,
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub completed_files: u64,
    pub speed_bytes_per_sec: f64,
    pub eta_seconds: Option<u64>,
    pub percentage: Option<f64>,
    pub current_file: Option<String>,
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
    transfers: Option<u64>,
    speed: Option<f64>,
    eta: Option<u64>,
    #[serde(default)]
    transferring: Vec<RcloneTransferringItem>,
}

#[derive(Debug, serde::Deserialize)]
struct RcloneTransferringItem {
    name: Option<String>,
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
        Some(((bytes as f64 / total as f64) * 100.0).min(100.0))
    } else {
        None
    };
    let current_file = stats
        .transferring
        .into_iter()
        .find_map(|item| item.name)
        .filter(|n| !n.trim().is_empty());

    Some(TransferProgressSnapshot {
        transfer_id: transfer_id.to_string(),
        status: "running".to_string(),
        bytes_transferred: bytes,
        total_bytes: total,
        completed_files: stats.transfers.unwrap_or(0),
        speed_bytes_per_sec: stats.speed.unwrap_or(0.0),
        eta_seconds: stats.eta,
        percentage,
        current_file,
    })
}

pub struct TransferQueue {
    db: Arc<DatabaseManager>,
    executor: Arc<MigrationExecutor>,
    semaphore: Arc<Semaphore>,
    active_cancellations: Arc<Mutex<HashMap<String, watch::Sender<bool>>>>,
    app_handle: Option<tauri::AppHandle>,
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
            app_handle: None,
        }
    }

    pub fn with_app_handle(
        db: Arc<DatabaseManager>,
        executor: Arc<MigrationExecutor>,
        max_concurrent_jobs: usize,
        app_handle: tauri::AppHandle,
    ) -> Self {
        Self {
            db,
            executor,
            semaphore: Arc::new(Semaphore::new(max_concurrent_jobs.clamp(1, 4))),
            active_cancellations: Arc::new(Mutex::new(HashMap::new())),
            app_handle: Some(app_handle),
        }
    }

    /// Marks interrupted `running` transfers from a previous session as `paused`,
    /// and re-enqueues any `queued` transfers so they are never stranded.
    pub fn recover_on_startup(&self) -> AppResult<usize> {
        let paused_count = self.db.mark_interrupted_transfers_paused()?;
        if paused_count > 0 {
            let _ = self.db.record_activity(
                "transfer",
                "recovery",
                &format!(
                    "Marked {paused_count} interrupted transfer(s) as paused for safe recovery"
                ),
                "warning",
            );
        }

        let queued = self.db.list_queued_transfers()?;
        let queued_count = queued.len();
        for job in queued {
            let policy = parse_conflict_policy(&job.conflict_policy);
            self.spawn_job(job, policy);
        }
        if queued_count > 0 {
            let _ = self.db.record_activity(
                "transfer",
                "recovery",
                &format!("Re-enqueued {queued_count} pending queued transfer(s) after restart"),
                "info",
            );
        }

        Ok(paused_count + queued_count)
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
        let policy = parse_conflict_policy(&record.conflict_policy);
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
        if target_status == "cancelled" {
            let _ = self.db.mark_transfer_items_status(transfer_id, "cancelled");
        }
        Ok(())
    }

    fn spawn_job(&self, record: TransferRecord, policy: MigrationConflictPolicy) {
        let db = Arc::clone(&self.db);
        let executor = Arc::clone(&self.executor);
        let semaphore = Arc::clone(&self.semaphore);
        let cancellations = Arc::clone(&self.active_cancellations);
        let app_handle = self.app_handle.clone();

        let (cancel_tx, mut cancel_rx) = watch::channel(false);
        if let Ok(mut guard) = cancellations.lock() {
            guard.insert(record.id.clone(), cancel_tx);
        }

        tauri::async_runtime::spawn(async move {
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
            let _ = db.mark_transfer_items_status(&record.id, "in_progress");

            let transfer_id = record.id.clone();
            let mut last_bytes = record.transferred_bytes;
            let mut last_files = record.completed_files;
            let max_attempts = 3u32;
            let mut final_result: AppResult<()> = Ok(());

            for attempt in 1..=max_attempts {
                if *cancel_rx.borrow() {
                    final_result = Err(AppError::Rclone("Transfer cancelled by user".to_string()));
                    break;
                }

                let db_progress = Arc::clone(&db);
                let handle_progress = app_handle.clone();
                let tid = transfer_id.clone();

                let attempt_res = executor
                    .execute_copy(
                        ExecuteCopyParams {
                            source_account_id: &record.source_account_id,
                            source_path: &record.source_path,
                            destination_account_id: &record.destination_account_id,
                            destination_path: &record.destination_path,
                            conflict_policy: policy,
                            concurrency: 4,
                        },
                        cancel_rx.clone(),
                        |line| {
                            if let Some(snap) = parse_rclone_progress_line(&tid, line) {
                                last_bytes = snap.bytes_transferred as i64;
                                last_files = snap.completed_files as i64;
                                let _ = db_progress.update_transfer_status(
                                    &tid,
                                    "running",
                                    last_files,
                                    record.failed_files,
                                    last_bytes,
                                    None,
                                );
                                if let Some(h) = &handle_progress {
                                    let _ = h.emit("transfer-progress", &snap);
                                }
                            }
                        },
                    )
                    .await;

                match attempt_res {
                    Ok(()) => {
                        final_result = Ok(());
                        break;
                    }
                    Err(err) => {
                        final_result = Err(err);
                        if *cancel_rx.borrow() || attempt == max_attempts {
                            break;
                        }
                        let backoff = Duration::from_secs(2u64.pow(attempt));
                        tokio::select! {
                            _ = cancel_rx.changed() => break,
                            _ = tokio::time::sleep(backoff) => {}
                        }
                    }
                }
            }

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

            match final_result {
                Ok(()) => {
                    let _ = db.update_transfer_status(
                        &record.id,
                        "completed",
                        record.total_files,
                        0,
                        record.total_bytes.max(last_bytes),
                        None,
                    );
                    let _ = db.mark_transfer_items_status(&record.id, "completed");
                    if let Some(h) = &app_handle {
                        let _ = h.emit(
                            "transfer-progress",
                            TransferProgressSnapshot {
                                transfer_id: record.id.clone(),
                                status: "completed".to_string(),
                                bytes_transferred: record.total_bytes.max(last_bytes) as u64,
                                total_bytes: record.total_bytes.max(last_bytes) as u64,
                                completed_files: record.total_files as u64,
                                speed_bytes_per_sec: 0.0,
                                eta_seconds: Some(0),
                                percentage: Some(100.0),
                                current_file: None,
                            },
                        );
                    }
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
                        last_files,
                        record.total_files.saturating_sub(last_files),
                        last_bytes,
                        Some(&safe_err),
                    );
                    let _ = db.mark_transfer_items_status(&record.id, "failed");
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

fn parse_conflict_policy(value: &str) -> MigrationConflictPolicy {
    match value {
        "replace" => MigrationConflictPolicy::Replace,
        "keep_both" => MigrationConflictPolicy::KeepBoth,
        _ => MigrationConflictPolicy::Skip,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rclone_json_stats_line() {
        let line = r#"{"level":"info","msg":"stats","stats":{"bytes":512,"totalBytes":1024,"transfers":1,"speed":256.0,"eta":2,"transferring":[{"name":"docs/a.pdf"}]}}"#;
        let snap = parse_rclone_progress_line("tx-1", line).expect("should parse stats");
        assert_eq!(snap.bytes_transferred, 512);
        assert_eq!(snap.total_bytes, 1024);
        assert_eq!(snap.completed_files, 1);
        assert_eq!(snap.percentage, Some(50.0));
        assert_eq!(snap.eta_seconds, Some(2));
        assert_eq!(snap.current_file.as_deref(), Some("docs/a.pdf"));
    }

    #[test]
    fn handles_unknown_total_bytes_without_fake_percentage() {
        let line =
            r#"{"level":"info","msg":"stats","stats":{"bytes":512,"totalBytes":0,"speed":128.0}}"#;
        let snap = parse_rclone_progress_line("tx-2", line).expect("should parse stats");
        assert_eq!(snap.percentage, None);
    }
}
