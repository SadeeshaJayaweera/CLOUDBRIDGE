use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;

use crate::core::cloud_explorer::normalize_cloud_path;
use crate::db::DatabaseManager;
use crate::error::AppResult;
use crate::providers::rclone_ops::format_remote_target;
use crate::providers::{ProviderKind, ProviderRegistry};
use crate::rclone::{EphemeralConfigFile, RcloneProcessManager, RcloneSubcommand};
use crate::security::{redact_sensitive, CredentialManager};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationMode {
    ChecksumAndSize,
    SizeOnly,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VerificationReport {
    pub transfer_id: String,
    pub mode: VerificationMode,
    pub passed: bool,
    pub summary: String,
    pub details: Option<String>,
}

pub fn select_verification_mode(
    src_supports_hash: bool,
    dst_supports_hash: bool,
) -> VerificationMode {
    if src_supports_hash && dst_supports_hash {
        VerificationMode::ChecksumAndSize
    } else {
        VerificationMode::SizeOnly
    }
}

pub fn build_check_args(src_target: &str, dst_target: &str, mode: VerificationMode) -> Vec<String> {
    let mut args = vec![
        src_target.to_string(),
        dst_target.to_string(),
        "--one-way".to_string(),
    ];
    if mode == VerificationMode::SizeOnly {
        args.push("--size-only".to_string());
    }
    args
}

pub async fn verify_transfer_integrity(
    db: &Arc<DatabaseManager>,
    credentials: &Arc<CredentialManager>,
    registry: &Arc<ProviderRegistry>,
    rclone: &Arc<RcloneProcessManager>,
    transfer_id: &str,
) -> AppResult<VerificationReport> {
    let transfer = db.get_transfer(transfer_id)?;
    let src_acct = db.get_account(&transfer.source_account_id)?;
    let dst_acct = db.get_account(&transfer.destination_account_id)?;

    let src_provider = registry.get(ProviderKind::parse(&src_acct.provider)?)?;
    let dst_provider = registry.get(ProviderKind::parse(&dst_acct.provider)?)?;

    let mode = select_verification_mode(
        src_provider.capabilities().supports_content_hash,
        dst_provider.capabilities().supports_content_hash,
    );

    let src_secret = credentials.load_secret(&src_acct.credential_ref)?;
    let dst_secret = credentials.load_secret(&dst_acct.credential_ref)?;
    let cfg = EphemeralConfigFile::create(&format!(
        "{}\n{}",
        src_provider.build_rclone_remote_section("cb_src", &src_secret)?,
        dst_provider.build_rclone_remote_section("cb_dst", &dst_secret)?
    ))?;

    let src_target = format_remote_target("cb_src", &normalize_cloud_path(&transfer.source_path)?)?;
    let dst_target =
        format_remote_target("cb_dst", &normalize_cloud_path(&transfer.destination_path)?)?;
    let args = build_check_args(&src_target, &dst_target, mode);

    match rclone
        .run_with_config(
            &cfg,
            RcloneSubcommand::Check,
            &args,
            Duration::from_secs(120),
        )
        .await
    {
        Ok(_) => {
            let summary = match mode {
                VerificationMode::ChecksumAndSize => {
                    "All files matched size and provider checksums.".to_string()
                }
                VerificationMode::SizeOnly => {
                    "All files matched size (provider hash unavailable; size-only check used)."
                        .to_string()
                }
            };
            let _ = db.record_activity("transfer", "verify", &summary, "info");
            Ok(VerificationReport {
                transfer_id: transfer_id.to_string(),
                mode,
                passed: true,
                summary,
                details: None,
            })
        }
        Err(err) => {
            let safe_err = redact_sensitive(&err.to_string());
            let _ = db.record_activity(
                "transfer",
                "verify_failed",
                &format!("Verification failed for {transfer_id}: {safe_err}"),
                "warning",
            );
            Ok(VerificationReport {
                transfer_id: transfer_id.to_string(),
                mode,
                passed: false,
                summary: "Integrity verification detected mismatches or missing files.".to_string(),
                details: Some(safe_err),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selects_size_only_when_provider_lacks_hashes() {
        assert_eq!(
            select_verification_mode(true, true),
            VerificationMode::ChecksumAndSize
        );
        assert_eq!(
            select_verification_mode(true, false),
            VerificationMode::SizeOnly
        );

        let args = build_check_args("cb_src:a", "cb_dst:b", VerificationMode::SizeOnly);
        assert!(args.contains(&"--one-way".to_string()));
        assert!(args.contains(&"--size-only".to_string()));
    }
}
