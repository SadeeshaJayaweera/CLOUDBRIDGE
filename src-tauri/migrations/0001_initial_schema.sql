-- CloudBridge Initial Schema (v1)
-- Never store plaintext OAuth tokens, refresh tokens, or passwords in SQLite.

CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY,
    provider TEXT NOT NULL CHECK (provider IN ('onedrive', 'gdrive', 'mega')),
    display_name TEXT NOT NULL,
    account_identifier TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('connected', 'expired', 'disconnected', 'error')),
    credential_ref TEXT NOT NULL,
    last_validated_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_accounts_provider ON accounts(provider);
CREATE INDEX IF NOT EXISTS idx_accounts_status ON accounts(status);

CREATE TABLE IF NOT EXISTS transfers (
    id TEXT PRIMARY KEY,
    source_account_id TEXT NOT NULL,
    destination_account_id TEXT NOT NULL,
    source_path TEXT NOT NULL,
    destination_path TEXT NOT NULL,
    conflict_policy TEXT NOT NULL CHECK (conflict_policy IN ('skip', 'replace', 'keep_both')),
    status TEXT NOT NULL CHECK (status IN ('queued', 'running', 'paused', 'completed', 'partial', 'failed', 'cancelled')),
    total_files INTEGER NOT NULL DEFAULT 0,
    completed_files INTEGER NOT NULL DEFAULT 0,
    failed_files INTEGER NOT NULL DEFAULT 0,
    total_bytes INTEGER NOT NULL DEFAULT 0,
    transferred_bytes INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    completed_at TEXT,
    FOREIGN KEY (source_account_id) REFERENCES accounts(id) ON DELETE RESTRICT,
    FOREIGN KEY (destination_account_id) REFERENCES accounts(id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_transfers_status ON transfers(status);
CREATE INDEX IF NOT EXISTS idx_transfers_created_at ON transfers(created_at DESC);

CREATE TABLE IF NOT EXISTS transfer_items (
    id TEXT PRIMARY KEY,
    transfer_id TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL DEFAULT 0,
    transferred_bytes INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL CHECK (status IN ('pending', 'in_progress', 'completed', 'skipped', 'failed', 'cancelled')),
    checksum_verified INTEGER NOT NULL DEFAULT 0,
    retry_count INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (transfer_id) REFERENCES transfers(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_transfer_items_transfer_id ON transfer_items(transfer_id);
CREATE INDEX IF NOT EXISTS idx_transfer_items_status ON transfer_items(status);

CREATE TABLE IF NOT EXISTS sync_profiles (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    source_account_id TEXT NOT NULL,
    destination_account_id TEXT NOT NULL,
    source_path TEXT NOT NULL,
    destination_path TEXT NOT NULL,
    mode TEXT NOT NULL CHECK (mode IN ('one_way', 'incremental', 'bidirectional')),
    conflict_policy TEXT NOT NULL CHECK (conflict_policy IN ('keep_source', 'keep_destination', 'keep_both', 'ask_user')),
    schedule_cron TEXT,
    enabled INTEGER NOT NULL DEFAULT 0,
    last_run_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (source_account_id) REFERENCES accounts(id) ON DELETE RESTRICT,
    FOREIGN KEY (destination_account_id) REFERENCES accounts(id) ON DELETE RESTRICT
);

CREATE INDEX IF NOT EXISTS idx_sync_profiles_enabled ON sync_profiles(enabled);

CREATE TABLE IF NOT EXISTS sync_runs (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('running', 'completed', 'partial', 'failed', 'cancelled')),
    files_added INTEGER NOT NULL DEFAULT 0,
    files_updated INTEGER NOT NULL DEFAULT 0,
    conflicts_detected INTEGER NOT NULL DEFAULT 0,
    error_message TEXT,
    started_at TEXT NOT NULL,
    completed_at TEXT,
    FOREIGN KEY (profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_sync_runs_profile_id ON sync_runs(profile_id);

CREATE TABLE IF NOT EXISTS sync_baselines (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    relative_path TEXT NOT NULL,
    size_bytes INTEGER NOT NULL,
    source_modified_at TEXT,
    destination_modified_at TEXT,
    source_hash TEXT,
    destination_hash TEXT,
    updated_at TEXT NOT NULL,
    FOREIGN KEY (profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE,
    UNIQUE (profile_id, relative_path)
);

CREATE INDEX IF NOT EXISTS idx_sync_baselines_profile_id ON sync_baselines(profile_id);

CREATE TABLE IF NOT EXISTS conflicts (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL,
    sync_run_id TEXT,
    relative_path TEXT NOT NULL,
    reason TEXT NOT NULL,
    resolution_status TEXT NOT NULL CHECK (resolution_status IN ('pending', 'resolved_keep_source', 'resolved_keep_destination', 'resolved_keep_both', 'dismissed')),
    created_at TEXT NOT NULL,
    resolved_at TEXT,
    FOREIGN KEY (profile_id) REFERENCES sync_profiles(id) ON DELETE CASCADE,
    FOREIGN KEY (sync_run_id) REFERENCES sync_runs(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_conflicts_profile_status ON conflicts(profile_id, resolution_status);

CREATE TABLE IF NOT EXISTS activity_logs (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL,
    action TEXT NOT NULL,
    message TEXT NOT NULL,
    severity TEXT NOT NULL CHECK (severity IN ('info', 'warning', 'error')),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_activity_logs_created_at ON activity_logs(created_at DESC);

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
