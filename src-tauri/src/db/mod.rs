use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use uuid::Uuid;

use crate::error::{AppError, AppResult};

const MIGRATIONS: &[(i64, &str, &str)] = &[(
    1,
    "0001_initial_schema",
    include_str!("../../migrations/0001_initial_schema.sql"),
)];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountRecord {
    pub id: String,
    pub provider: String,
    pub display_name: String,
    pub account_identifier: String,
    pub status: String,
    pub credential_ref: String,
    pub last_validated_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferRecord {
    pub id: String,
    pub source_account_id: String,
    pub destination_account_id: String,
    pub source_path: String,
    pub destination_path: String,
    pub conflict_policy: String,
    pub status: String,
    pub total_files: i64,
    pub completed_files: i64,
    pub failed_files: i64,
    pub total_bytes: i64,
    pub transferred_bytes: i64,
    pub error_message: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferItemRecord {
    pub id: String,
    pub transfer_id: String,
    pub relative_path: String,
    pub size_bytes: i64,
    pub transferred_bytes: i64,
    pub status: String,
    pub checksum_verified: bool,
    pub retry_count: i64,
    pub error_message: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncProfileRecord {
    pub id: String,
    pub name: String,
    pub source_account_id: String,
    pub destination_account_id: String,
    pub source_path: String,
    pub destination_path: String,
    pub mode: String,
    pub conflict_policy: String,
    pub schedule_cron: Option<String>,
    pub enabled: bool,
    pub last_run_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRunRecord {
    pub id: String,
    pub profile_id: String,
    pub status: String,
    pub files_added: i64,
    pub files_updated: i64,
    pub conflicts_detected: i64,
    pub error_message: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncBaselineEntry {
    pub id: String,
    pub profile_id: String,
    pub relative_path: String,
    pub size_bytes: i64,
    pub source_modified_at: Option<String>,
    pub destination_modified_at: Option<String>,
    pub source_hash: Option<String>,
    pub destination_hash: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictRecord {
    pub id: String,
    pub profile_id: String,
    pub sync_run_id: Option<String>,
    pub relative_path: String,
    pub reason: String,
    pub resolution_status: String,
    pub created_at: String,
    pub resolved_at: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummary {
    pub connected_accounts: i64,
    pub active_transfers: i64,
    pub completed_migrations: i64,
    pub failed_transfers: i64,
    pub total_bytes_transferred: i64,
    pub active_sync_profiles: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityLogEntry {
    pub id: String,
    pub category: String,
    pub action: String,
    pub message: String,
    pub severity: String,
    pub created_at: String,
}

pub struct DatabaseManager {
    conn: Mutex<Connection>,
    db_path: PathBuf,
}

impl DatabaseManager {
    /// Opens (or creates) the SQLite database at `db_path`, applies restrictive permissions,
    /// enables foreign keys + WAL mode, and runs pending versioned migrations.
    pub fn open(db_path: &Path) -> AppResult<Self> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                AppError::Database(format!("Failed to create database directory: {e}"))
            })?;
            restrict_dir_permissions(parent)?;
        }

        let conn = Connection::open(db_path)
            .map_err(|e| AppError::Database(format!("Failed to open SQLite database: {e}")))?;

        restrict_file_permissions(db_path)?;

        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )
        .map_err(|e| AppError::Database(format!("Failed to configure SQLite pragmas: {e}")))?;

        let manager = Self {
            conn: Mutex::new(conn),
            db_path: db_path.to_path_buf(),
        };
        manager.run_migrations()?;
        Ok(manager)
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn run_migrations(&self) -> AppResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;

        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL
            );",
        )
        .map_err(|e| AppError::Database(format!("Failed to ensure schema_migrations: {e}")))?;

        for &(version, name, sql) in MIGRATIONS {
            let already_applied: Option<i64> = conn
                .query_row(
                    "SELECT version FROM schema_migrations WHERE version = ?1",
                    params![version],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|e| {
                    AppError::Database(format!("Failed to check migration {version}: {e}"))
                })?;

            if already_applied.is_some() {
                continue;
            }

            let tx = conn.transaction().map_err(|e| {
                AppError::Database(format!("Failed to start migration transaction: {e}"))
            })?;

            tx.execute_batch(sql).map_err(|e| {
                AppError::Database(format!("Failed to execute migration {name}: {e}"))
            })?;

            tx.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?1, ?2, ?3)",
                params![version, name, Utc::now().to_rfc3339()],
            )
            .map_err(|e| AppError::Database(format!("Failed to record migration {name}: {e}")))?;

            tx.commit().map_err(|e| {
                AppError::Database(format!("Failed to commit migration {name}: {e}"))
            })?;
        }

        Ok(())
    }

    pub fn get_dashboard_summary(&self) -> AppResult<DashboardSummary> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;

        let connected_accounts: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM accounts WHERE status = 'connected'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let active_transfers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transfers WHERE status IN ('queued', 'running', 'paused')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let completed_migrations: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transfers WHERE status = 'completed'",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let failed_transfers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transfers WHERE status IN ('failed', 'partial')",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let total_bytes_transferred: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(transferred_bytes), 0) FROM transfers",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let active_sync_profiles: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_profiles WHERE enabled = 1",
                [],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        Ok(DashboardSummary {
            connected_accounts,
            active_transfers,
            completed_migrations,
            failed_transfers,
            total_bytes_transferred,
            active_sync_profiles,
        })
    }

    pub fn record_activity(
        &self,
        category: &str,
        action: &str,
        message: &str,
        severity: &str,
    ) -> AppResult<()> {
        if !matches!(severity, "info" | "warning" | "error") {
            return Err(AppError::Validation(format!(
                "Invalid activity severity: {severity}"
            )));
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO activity_logs (id, category, action, message, severity, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                category,
                action,
                message,
                severity,
                Utc::now().to_rfc3339()
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_activity_logs(&self, limit: i64) -> AppResult<Vec<ActivityLogEntry>> {
        let clamped_limit = limit.clamp(1, 200);
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;

        let mut stmt = conn
            .prepare(
                "SELECT id, category, action, message, severity, created_at
                 FROM activity_logs
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(params![clamped_limit], |row| {
                Ok(ActivityLogEntry {
                    id: row.get(0)?,
                    category: row.get(1)?,
                    action: row.get(2)?,
                    message: row.get(3)?,
                    severity: row.get(4)?,
                    created_at: row.get(5)?,
                })
            })
            .map_err(|e| AppError::Database(e.to_string()))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(items)
    }

    pub fn get_setting(&self, key: &str) -> AppResult<Option<String>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.query_row(
            "SELECT value FROM app_settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| AppError::Database(e.to_string()))
    }

    pub fn set_setting(&self, key: &str, value: &str) -> AppResult<()> {
        if key.trim().is_empty() || key.len() > 64 {
            return Err(AppError::Validation("Invalid setting key".to_string()));
        }
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO app_settings (key, value, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![key, value, Utc::now().to_rfc3339()],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn upsert_account(&self, account: &AccountRecord) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO accounts (id, provider, display_name, account_identifier, status, credential_ref, last_validated_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               display_name = excluded.display_name,
               account_identifier = excluded.account_identifier,
               status = excluded.status,
               last_validated_at = excluded.last_validated_at,
               updated_at = excluded.updated_at",
            params![
                account.id,
                account.provider,
                account.display_name,
                account.account_identifier,
                account.status,
                account.credential_ref,
                account.last_validated_at,
                account.created_at,
                account.updated_at
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_accounts(&self) -> AppResult<Vec<AccountRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, provider, display_name, account_identifier, status, credential_ref, last_validated_at, created_at, updated_at
                 FROM accounts
                 ORDER BY created_at DESC",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], |row| {
                Ok(AccountRecord {
                    id: row.get(0)?,
                    provider: row.get(1)?,
                    display_name: row.get(2)?,
                    account_identifier: row.get(3)?,
                    status: row.get(4)?,
                    credential_ref: row.get(5)?,
                    last_validated_at: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })
            .map_err(|e| AppError::Database(e.to_string()))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(items)
    }

    pub fn get_account(&self, account_id: &str) -> AppResult<AccountRecord> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.query_row(
            "SELECT id, provider, display_name, account_identifier, status, credential_ref, last_validated_at, created_at, updated_at
             FROM accounts WHERE id = ?1",
            params![account_id],
            |row| {
                Ok(AccountRecord {
                    id: row.get(0)?,
                    provider: row.get(1)?,
                    display_name: row.get(2)?,
                    account_identifier: row.get(3)?,
                    status: row.get(4)?,
                    credential_ref: row.get(5)?,
                    last_validated_at: row.get(6)?,
                    created_at: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            },
        )
        .optional()
        .map_err(|e| AppError::Database(e.to_string()))?
        .ok_or_else(|| AppError::Validation(format!("Account not found: {account_id}")))
    }

    pub fn update_account_status(
        &self,
        account_id: &str,
        status: &str,
        last_validated_at: Option<&str>,
    ) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "UPDATE accounts SET status = ?1, last_validated_at = COALESCE(?2, last_validated_at), updated_at = ?3 WHERE id = ?4",
            params![status, last_validated_at, Utc::now().to_rfc3339(), account_id],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn delete_account(&self, account_id: &str) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute("DELETE FROM accounts WHERE id = ?1", params![account_id])
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn count_account_references(&self, account_id: &str) -> AppResult<(i64, i64)> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let transfers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM transfers WHERE source_account_id = ?1 OR destination_account_id = ?1",
                params![account_id],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        let sync_profiles: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sync_profiles WHERE source_account_id = ?1 OR destination_account_id = ?1",
                params![account_id],
                |r| r.get(0),
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok((transfers, sync_profiles))
    }

    pub fn create_transfer_with_items(
        &self,
        transfer: &TransferRecord,
        items: &[TransferItemRecord],
    ) -> AppResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Database(e.to_string()))?;

        tx.execute(
            "INSERT INTO transfers (id, source_account_id, destination_account_id, source_path, destination_path, conflict_policy, status, total_files, completed_files, failed_files, total_bytes, transferred_bytes, error_message, created_at, updated_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                transfer.id,
                transfer.source_account_id,
                transfer.destination_account_id,
                transfer.source_path,
                transfer.destination_path,
                transfer.conflict_policy,
                transfer.status,
                transfer.total_files,
                transfer.completed_files,
                transfer.failed_files,
                transfer.total_bytes,
                transfer.transferred_bytes,
                transfer.error_message,
                transfer.created_at,
                transfer.updated_at,
                transfer.completed_at
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;

        for item in items {
            tx.execute(
                "INSERT INTO transfer_items (id, transfer_id, relative_path, size_bytes, transferred_bytes, status, checksum_verified, retry_count, error_message, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    item.id,
                    item.transfer_id,
                    item.relative_path,
                    item.size_bytes,
                    item.transferred_bytes,
                    item.status,
                    if item.checksum_verified { 1 } else { 0 },
                    item.retry_count,
                    item.error_message,
                    item.updated_at
                ],
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        }

        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_transfers(&self) -> AppResult<Vec<TransferRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, source_account_id, destination_account_id, source_path, destination_path, conflict_policy, status, total_files, completed_files, failed_files, total_bytes, transferred_bytes, error_message, created_at, updated_at, completed_at
                 FROM transfers
                 ORDER BY created_at DESC",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let rows = stmt
            .query_map([], map_transfer_row)
            .map_err(|e| AppError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_transfer(&self, transfer_id: &str) -> AppResult<TransferRecord> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.query_row(
            "SELECT id, source_account_id, destination_account_id, source_path, destination_path, conflict_policy, status, total_files, completed_files, failed_files, total_bytes, transferred_bytes, error_message, created_at, updated_at, completed_at
             FROM transfers WHERE id = ?1",
            params![transfer_id],
            map_transfer_row,
        )
        .optional()
        .map_err(|e| AppError::Database(e.to_string()))?
        .ok_or_else(|| AppError::Validation(format!("Transfer not found: {transfer_id}")))
    }

    pub fn list_transfer_items(&self, transfer_id: &str) -> AppResult<Vec<TransferItemRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, transfer_id, relative_path, size_bytes, transferred_bytes, status, checksum_verified, retry_count, error_message, updated_at
                 FROM transfer_items WHERE transfer_id = ?1 ORDER BY relative_path ASC",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;

        let rows = stmt
            .query_map(params![transfer_id], |row| {
                Ok(TransferItemRecord {
                    id: row.get(0)?,
                    transfer_id: row.get(1)?,
                    relative_path: row.get(2)?,
                    size_bytes: row.get(3)?,
                    transferred_bytes: row.get(4)?,
                    status: row.get(5)?,
                    checksum_verified: row.get::<_, i64>(6)? != 0,
                    retry_count: row.get(7)?,
                    error_message: row.get(8)?,
                    updated_at: row.get(9)?,
                })
            })
            .map_err(|e| AppError::Database(e.to_string()))?;

        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn update_transfer_status(
        &self,
        transfer_id: &str,
        status: &str,
        completed_files: i64,
        failed_files: i64,
        transferred_bytes: i64,
        error_message: Option<&str>,
    ) -> AppResult<()> {
        let now = Utc::now().to_rfc3339();
        let completed_at = if matches!(status, "completed" | "partial" | "failed" | "cancelled") {
            Some(now.clone())
        } else {
            None
        };
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "UPDATE transfers
             SET status = ?1, completed_files = ?2, failed_files = ?3, transferred_bytes = ?4, error_message = ?5, updated_at = ?6, completed_at = COALESCE(?7, completed_at)
             WHERE id = ?8",
            params![
                status,
                completed_files,
                failed_files,
                transferred_bytes,
                error_message,
                now,
                completed_at,
                transfer_id
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn mark_interrupted_transfers_paused(&self) -> AppResult<usize> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let count = conn
            .execute(
                "UPDATE transfers
                 SET status = 'paused', error_message = 'Interrupted by application restart; ready to resume', updated_at = ?1
                 WHERE status = 'running'",
                params![Utc::now().to_rfc3339()],
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(count)
    }

    pub fn list_queued_transfers(&self) -> AppResult<Vec<TransferRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, source_account_id, destination_account_id, source_path, destination_path, conflict_policy, status, total_files, completed_files, failed_files, total_bytes, transferred_bytes, error_message, created_at, updated_at, completed_at
                 FROM transfers WHERE status = 'queued' ORDER BY created_at ASC",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], map_transfer_row)
            .map_err(|e| AppError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn mark_transfer_items_status(&self, transfer_id: &str, status: &str) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "UPDATE transfer_items SET status = ?1, updated_at = ?2 WHERE transfer_id = ?3",
            params![status, Utc::now().to_rfc3339(), transfer_id],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn upsert_sync_profile(&self, profile: &SyncProfileRecord) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO sync_profiles (id, name, source_account_id, destination_account_id, source_path, destination_path, mode, conflict_policy, schedule_cron, enabled, last_run_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
             ON CONFLICT(id) DO UPDATE SET
               name = excluded.name,
               mode = excluded.mode,
               conflict_policy = excluded.conflict_policy,
               schedule_cron = excluded.schedule_cron,
               enabled = excluded.enabled,
               last_run_at = excluded.last_run_at,
               updated_at = excluded.updated_at",
            params![
                profile.id,
                profile.name,
                profile.source_account_id,
                profile.destination_account_id,
                profile.source_path,
                profile.destination_path,
                profile.mode,
                profile.conflict_policy,
                profile.schedule_cron,
                if profile.enabled { 1 } else { 0 },
                profile.last_run_at,
                profile.created_at,
                profile.updated_at
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_sync_profiles(&self) -> AppResult<Vec<SyncProfileRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, name, source_account_id, destination_account_id, source_path, destination_path, mode, conflict_policy, schedule_cron, enabled, last_run_at, created_at, updated_at
                 FROM sync_profiles ORDER BY created_at DESC",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], map_sync_profile_row)
            .map_err(|e| AppError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn get_sync_profile(&self, profile_id: &str) -> AppResult<SyncProfileRecord> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.query_row(
            "SELECT id, name, source_account_id, destination_account_id, source_path, destination_path, mode, conflict_policy, schedule_cron, enabled, last_run_at, created_at, updated_at
             FROM sync_profiles WHERE id = ?1",
            params![profile_id],
            map_sync_profile_row,
        )
        .optional()
        .map_err(|e| AppError::Database(e.to_string()))?
        .ok_or_else(|| AppError::Validation(format!("Sync profile not found: {profile_id}")))
    }

    pub fn set_sync_profile_enabled(&self, profile_id: &str, enabled: bool) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "UPDATE sync_profiles SET enabled = ?1, updated_at = ?2 WHERE id = ?3",
            params![
                if enabled { 1 } else { 0 },
                Utc::now().to_rfc3339(),
                profile_id
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn record_sync_run(&self, run: &SyncRunRecord) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO sync_runs (id, profile_id, status, files_added, files_updated, conflicts_detected, error_message, started_at, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(id) DO UPDATE SET
               status = excluded.status,
               files_added = excluded.files_added,
               files_updated = excluded.files_updated,
               conflicts_detected = excluded.conflicts_detected,
               error_message = excluded.error_message,
               completed_at = excluded.completed_at",
            params![
                run.id,
                run.profile_id,
                run.status,
                run.files_added,
                run.files_updated,
                run.conflicts_detected,
                run.error_message,
                run.started_at,
                run.completed_at
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_sync_runs(&self, profile_id: &str) -> AppResult<Vec<SyncRunRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, profile_id, status, files_added, files_updated, conflicts_detected, error_message, started_at, completed_at
                 FROM sync_runs WHERE profile_id = ?1 ORDER BY started_at DESC LIMIT 25",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![profile_id], |row| {
                Ok(SyncRunRecord {
                    id: row.get(0)?,
                    profile_id: row.get(1)?,
                    status: row.get(2)?,
                    files_added: row.get(3)?,
                    files_updated: row.get(4)?,
                    conflicts_detected: row.get(5)?,
                    error_message: row.get(6)?,
                    started_at: row.get(7)?,
                    completed_at: row.get(8)?,
                })
            })
            .map_err(|e| AppError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn replace_sync_baseline(
        &self,
        profile_id: &str,
        entries: &[SyncBaselineEntry],
    ) -> AppResult<()> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let tx = conn
            .transaction()
            .map_err(|e| AppError::Database(e.to_string()))?;
        tx.execute(
            "DELETE FROM sync_baselines WHERE profile_id = ?1",
            params![profile_id],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        for entry in entries {
            tx.execute(
                "INSERT INTO sync_baselines (id, profile_id, relative_path, size_bytes, source_modified_at, destination_modified_at, source_hash, destination_hash, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    entry.id,
                    entry.profile_id,
                    entry.relative_path,
                    entry.size_bytes,
                    entry.source_modified_at,
                    entry.destination_modified_at,
                    entry.source_hash,
                    entry.destination_hash,
                    entry.updated_at
                ],
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        }
        tx.commit().map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_sync_baseline(&self, profile_id: &str) -> AppResult<Vec<SyncBaselineEntry>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, profile_id, relative_path, size_bytes, source_modified_at, destination_modified_at, source_hash, destination_hash, updated_at
                 FROM sync_baselines WHERE profile_id = ?1",
            )
            .map_err(|e| AppError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![profile_id], |row| {
                Ok(SyncBaselineEntry {
                    id: row.get(0)?,
                    profile_id: row.get(1)?,
                    relative_path: row.get(2)?,
                    size_bytes: row.get(3)?,
                    source_modified_at: row.get(4)?,
                    destination_modified_at: row.get(5)?,
                    source_hash: row.get(6)?,
                    destination_hash: row.get(7)?,
                    updated_at: row.get(8)?,
                })
            })
            .map_err(|e| AppError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn insert_conflict(&self, conflict: &ConflictRecord) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "INSERT INTO conflicts (id, profile_id, sync_run_id, relative_path, reason, resolution_status, created_at, resolved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                conflict.id,
                conflict.profile_id,
                conflict.sync_run_id,
                conflict.relative_path,
                conflict.reason,
                conflict.resolution_status,
                conflict.created_at,
                conflict.resolved_at
            ],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }

    pub fn list_conflicts(&self, only_pending: bool) -> AppResult<Vec<ConflictRecord>> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        let sql = if only_pending {
            "SELECT id, profile_id, sync_run_id, relative_path, reason, resolution_status, created_at, resolved_at
             FROM conflicts WHERE resolution_status = 'pending' ORDER BY created_at DESC"
        } else {
            "SELECT id, profile_id, sync_run_id, relative_path, reason, resolution_status, created_at, resolved_at
             FROM conflicts ORDER BY created_at DESC"
        };
        let mut stmt = conn
            .prepare(sql)
            .map_err(|e| AppError::Database(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(ConflictRecord {
                    id: row.get(0)?,
                    profile_id: row.get(1)?,
                    sync_run_id: row.get(2)?,
                    relative_path: row.get(3)?,
                    reason: row.get(4)?,
                    resolution_status: row.get(5)?,
                    created_at: row.get(6)?,
                    resolved_at: row.get(7)?,
                })
            })
            .map_err(|e| AppError::Database(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| AppError::Database(e.to_string()))?);
        }
        Ok(out)
    }

    pub fn resolve_conflict(&self, conflict_id: &str, resolution_status: &str) -> AppResult<()> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| AppError::Database("Database mutex poisoned".to_string()))?;
        conn.execute(
            "UPDATE conflicts SET resolution_status = ?1, resolved_at = ?2 WHERE id = ?3",
            params![resolution_status, Utc::now().to_rfc3339(), conflict_id],
        )
        .map_err(|e| AppError::Database(e.to_string()))?;
        Ok(())
    }
}

fn map_sync_profile_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SyncProfileRecord> {
    Ok(SyncProfileRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        source_account_id: row.get(2)?,
        destination_account_id: row.get(3)?,
        source_path: row.get(4)?,
        destination_path: row.get(5)?,
        mode: row.get(6)?,
        conflict_policy: row.get(7)?,
        schedule_cron: row.get(8)?,
        enabled: row.get::<_, i64>(9)? != 0,
        last_run_at: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn map_transfer_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<TransferRecord> {
    Ok(TransferRecord {
        id: row.get(0)?,
        source_account_id: row.get(1)?,
        destination_account_id: row.get(2)?,
        source_path: row.get(3)?,
        destination_path: row.get(4)?,
        conflict_policy: row.get(5)?,
        status: row.get(6)?,
        total_files: row.get(7)?,
        completed_files: row.get(8)?,
        failed_files: row.get(9)?,
        total_bytes: row.get(10)?,
        transferred_bytes: row.get(11)?,
        error_message: row.get(12)?,
        created_at: row.get(13)?,
        updated_at: row.get(14)?,
        completed_at: row.get(15)?,
    })
}

#[cfg(unix)]
fn restrict_dir_permissions(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        .map_err(|e| AppError::Database(format!("Failed to set directory permissions: {e}")))
}

#[cfg(not(unix))]
fn restrict_dir_permissions(_path: &Path) -> AppResult<()> {
    Ok(())
}

#[cfg(unix)]
fn restrict_file_permissions(path: &Path) -> AppResult<()> {
    use std::os::unix::fs::PermissionsExt;
    if path.exists() {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600)).map_err(|e| {
            AppError::Database(format!("Failed to set database file permissions: {e}"))
        })?;
    }
    Ok(())
}

#[cfg(not(unix))]
fn restrict_file_permissions(_path: &Path) -> AppResult<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn test_db() -> (TempDir, DatabaseManager) {
        let dir = TempDir::new().expect("temp dir should be created");
        let path = dir.path().join("cloudbridge.db");
        let db = DatabaseManager::open(&path).expect("database should open");
        (dir, db)
    }

    #[test]
    fn migrations_create_all_required_tables_and_are_idempotent() {
        let (dir, db) = test_db();
        let path = dir.path().join("cloudbridge.db");

        // Re-open to verify migration idempotency.
        drop(db);
        let db2 = DatabaseManager::open(&path).expect("re-opening database should succeed");
        let conn = db2.conn.lock().expect("mutex lock");

        let required_tables = [
            "accounts",
            "transfers",
            "transfer_items",
            "sync_profiles",
            "sync_runs",
            "sync_baselines",
            "conflicts",
            "activity_logs",
            "app_settings",
        ];

        for table in required_tables {
            let exists: Option<String> = conn
                .query_row(
                    "SELECT name FROM sqlite_master WHERE type='table' AND name=?1",
                    params![table],
                    |row| row.get(0),
                )
                .optional()
                .expect("query should succeed");
            assert_eq!(exists.as_deref(), Some(table), "Missing table {table}");
        }
    }

    #[test]
    fn empty_dashboard_summary_returns_zeros() {
        let (_dir, db) = test_db();
        let summary = db
            .get_dashboard_summary()
            .expect("summary query should succeed");
        assert_eq!(summary.connected_accounts, 0);
        assert_eq!(summary.active_transfers, 0);
        assert_eq!(summary.completed_migrations, 0);
        assert_eq!(summary.failed_transfers, 0);
        assert_eq!(summary.total_bytes_transferred, 0);
        assert_eq!(summary.active_sync_profiles, 0);
    }

    #[test]
    fn settings_and_activity_logs_persist() {
        let (_dir, db) = test_db();
        db.set_setting("theme", "dark").expect("set_setting");
        assert_eq!(
            db.get_setting("theme").expect("get_setting"),
            Some("dark".to_string())
        );

        db.record_activity("system", "startup", "Database initialized", "info")
            .expect("record_activity");
        let logs = db.list_activity_logs(10).expect("list_activity_logs");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].message, "Database initialized");
    }

    #[test]
    fn foreign_keys_are_enforced() {
        let (_dir, db) = test_db();
        let conn = db.conn.lock().expect("mutex lock");
        let res = conn.execute(
            "INSERT INTO transfer_items (id, transfer_id, relative_path, status, updated_at)
             VALUES ('item-1', 'nonexistent-transfer', 'a.txt', 'pending', '2026-01-01T00:00:00Z')",
            [],
        );
        assert!(
            res.is_err(),
            "foreign key constraint should reject orphan transfer_item"
        );
    }
}
