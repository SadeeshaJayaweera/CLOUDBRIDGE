use std::sync::Arc;

use tokio::sync::watch;

use crate::core::cloud_explorer::normalize_cloud_path;
use crate::db::DatabaseManager;
use crate::error::AppResult;
use crate::migration::MigrationConflictPolicy;
use crate::providers::rclone_ops::format_remote_target;
use crate::providers::{ProviderKind, ProviderRegistry};
use crate::rclone::{EphemeralConfigFile, RcloneProcessManager, RcloneSubcommand};
use crate::security::CredentialManager;

pub struct MigrationExecutor {
    db: Arc<DatabaseManager>,
    credentials: Arc<CredentialManager>,
    registry: Arc<ProviderRegistry>,
    rclone: Arc<RcloneProcessManager>,
}

pub struct ExecuteCopyParams<'a> {
    pub source_account_id: &'a str,
    pub source_path: &'a str,
    pub destination_account_id: &'a str,
    pub destination_path: &'a str,
    pub conflict_policy: MigrationConflictPolicy,
    pub concurrency: u8,
}

impl MigrationExecutor {
    pub fn new(
        db: Arc<DatabaseManager>,
        credentials: Arc<CredentialManager>,
        registry: Arc<ProviderRegistry>,
        rclone: Arc<RcloneProcessManager>,
    ) -> Self {
        Self {
            db,
            credentials,
            registry,
            rclone,
        }
    }

    pub fn build_ephemeral_config(
        &self,
        source_account_id: &str,
        destination_account_id: &str,
    ) -> AppResult<EphemeralConfigFile> {
        let src_acct = self.db.get_account(source_account_id)?;
        let dst_acct = self.db.get_account(destination_account_id)?;

        let src_provider = self
            .registry
            .get(ProviderKind::parse(&src_acct.provider)?)?;
        let dst_provider = self
            .registry
            .get(ProviderKind::parse(&dst_acct.provider)?)?;

        let src_secret = self.credentials.load_secret(&src_acct.credential_ref)?;
        let dst_secret = self.credentials.load_secret(&dst_acct.credential_ref)?;

        let src_section = src_provider.build_rclone_remote_section("cb_src", &src_secret)?;
        let dst_section = dst_provider.build_rclone_remote_section("cb_dst", &dst_secret)?;

        EphemeralConfigFile::create(&format!("{src_section}\n{dst_section}"))
    }

    pub async fn execute_copy<F>(
        &self,
        params: ExecuteCopyParams<'_>,
        cancel_rx: watch::Receiver<bool>,
        on_log_line: F,
    ) -> AppResult<()>
    where
        F: FnMut(&str) + Send,
    {
        let cfg =
            self.build_ephemeral_config(params.source_account_id, params.destination_account_id)?;
        let src_norm = normalize_cloud_path(params.source_path)?;
        let dst_norm = normalize_cloud_path(params.destination_path)?;
        let src_target = format_remote_target("cb_src", &src_norm)?;
        let dst_target = format_remote_target("cb_dst", &dst_norm)?;

        let args = build_copy_args(
            &src_target,
            &dst_target,
            params.conflict_policy,
            params.concurrency,
        );
        self.rclone
            .run_streaming_with_config(&cfg, RcloneSubcommand::Copy, &args, cancel_rx, on_log_line)
            .await
    }
}

pub fn build_copy_args(
    src_target: &str,
    dst_target: &str,
    conflict_policy: MigrationConflictPolicy,
    concurrency: u8,
) -> Vec<String> {
    let clamped = concurrency.clamp(1, 8);
    let mut args = vec![
        src_target.to_string(),
        dst_target.to_string(),
        "--use-json-log".to_string(),
        "--stats".to_string(),
        "1s".to_string(),
        "--transfers".to_string(),
        clamped.to_string(),
        "--retries".to_string(),
        "3".to_string(),
        "--low-level-retries".to_string(),
        "10".to_string(),
    ];

    match conflict_policy {
        MigrationConflictPolicy::Skip => {
            args.push("--ignore-existing".to_string());
        }
        MigrationConflictPolicy::KeepBoth => {
            args.push("--suffix".to_string());
            args.push(".cloudbridge-copy".to_string());
            args.push("--suffix-keep-extension".to_string());
        }
        MigrationConflictPolicy::Replace => {}
    }

    args
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_safe_copy_args_for_each_conflict_policy() {
        let skip_args = build_copy_args("cb_src:a", "cb_dst:b", MigrationConflictPolicy::Skip, 12);
        assert!(skip_args.contains(&"--ignore-existing".to_string()));
        assert!(skip_args.contains(&"8".to_string())); // clamped from 12 to 8

        let keep_args =
            build_copy_args("cb_src:a", "cb_dst:b", MigrationConflictPolicy::KeepBoth, 2);
        assert!(keep_args.contains(&"--suffix".to_string()));
        assert!(keep_args.contains(&"--suffix-keep-extension".to_string()));
    }
}
