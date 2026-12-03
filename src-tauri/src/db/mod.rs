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
