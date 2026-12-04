use std::fs;
use std::sync::Arc;
use std::time::Duration;

use cloudbridge_lib::core::account_manager::AccountManager;
use cloudbridge_lib::db::{DatabaseManager, TransferItemRecord, TransferRecord};
use cloudbridge_lib::error::AppError;
use cloudbridge_lib::migration::executor::{build_copy_args, MigrationExecutor};
use cloudbridge_lib::migration::queue::TransferQueue;
use cloudbridge_lib::migration::verifier::{build_check_args, VerificationMode};
use cloudbridge_lib::migration::{
    build_plan_from_items, is_rclone_dir_not_found, MigrationConflictPolicy,
};
use cloudbridge_lib::providers::rclone_ops::{rclone_list_items, rclone_list_recursive};
use cloudbridge_lib::providers::{AccountValidation, ProviderKind, ProviderRegistry};
use cloudbridge_lib::rclone::{EphemeralConfigFile, RcloneProcessManager, RcloneSubcommand};
use cloudbridge_lib::security::{redact_sensitive, CredentialManager, InMemoryCredentialBackend};
use tempfile::TempDir;
use tokio::sync::watch;

#[tokio::test]
async fn real_rclone_copy_and_integrity_check_succeed_on_isolated_dirs() {
    let rclone = RcloneProcessManager::discover();
    if rclone.binary_path().is_none() {
        return;
    }

    let tmp = TempDir::new().unwrap();
    let src_dir = tmp.path().join("src");
    let dst_dir = tmp.path().join("dst");
    fs::create_dir_all(&src_dir).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();
    fs::write(src_dir.join("hello.txt"), b"CloudBridge integrity test").unwrap();

    let cfg = EphemeralConfigFile::create("[local_src]\ntype = local\n[local_dst]\ntype = local\n")
        .unwrap();

    let copy_args = build_copy_args(
        &format!("local_src:{}", src_dir.display()),
        &format!("local_dst:{}", dst_dir.display()),
        MigrationConflictPolicy::Skip,
        2,
    );
    let (_tx, cancel_rx) = watch::channel(false);
    rclone
        .run_streaming_with_config(&cfg, RcloneSubcommand::Copy, &copy_args, cancel_rx, |_| {})
        .await
        .expect("rclone local copy should succeed");

    assert_eq!(
        fs::read_to_string(dst_dir.join("hello.txt")).unwrap(),
        "CloudBridge integrity test"
    );

    let check_args = build_check_args(
        &format!("local_src:{}", src_dir.display()),
        &format!("local_dst:{}", dst_dir.display()),
        VerificationMode::ChecksumAndSize,
    );
    rclone
        .run_with_config(
            &cfg,
            RcloneSubcommand::Check,
            &check_args,
            Duration::from_secs(15),
        )
        .await
        .expect("rclone check should pass");
}

#[test]
fn restart_recovery_marks_running_transfers_paused_and_preserves_bytes() {
    let dir = TempDir::new().unwrap();
    let db = Arc::new(DatabaseManager::open(&dir.path().join("cb.db")).unwrap());
    let creds = Arc::new(CredentialManager::with_backend(Arc::new(
        InMemoryCredentialBackend::default(),
    )));
    let rclone = Arc::new(RcloneProcessManager::discover());
    let registry = Arc::new(ProviderRegistry::new());
    let accts = AccountManager::new(
        Arc::clone(&db),
        Arc::clone(&creds),
        Arc::clone(&registry),
        Arc::clone(&rclone),
    );
    let a1 = accts
        .save_validated_account(
            ProviderKind::OneDrive,
            AccountValidation {
                valid: true,
                account_identifier: "a1@example.com".to_string(),
                display_name: "A1".to_string(),
                message: None,
            },
            r#"{"accessToken":"secret-token-value","clientId":"cid"}"#,
        )
        .unwrap();

    // Verify SQLite does not contain the secret token.
    let db_bytes = fs::read(dir.path().join("cb.db")).unwrap();
    let db_lossy = String::from_utf8_lossy(&db_bytes);
    assert!(!db_lossy.contains("secret-token-value"));

    let transfer = TransferRecord {
        id: "tx-interrupt".to_string(),
        source_account_id: a1.id.clone(),
        destination_account_id: a1.id,
        source_path: "/Docs".to_string(),
        destination_path: "/Backup".to_string(),
        conflict_policy: "skip".to_string(),
        status: "running".to_string(),
        total_files: 2,
        completed_files: 1,
        failed_files: 0,
        total_bytes: 2048,
        transferred_bytes: 1024,
        error_message: None,
        created_at: "2026-12-03T00:00:00Z".to_string(),
        updated_at: "2026-12-03T00:00:00Z".to_string(),
        completed_at: None,
    };
    let items = vec![TransferItemRecord {
        id: "item-1".to_string(),
        transfer_id: "tx-interrupt".to_string(),
        relative_path: "/Docs/a.txt".to_string(),
        size_bytes: 1024,
        transferred_bytes: 1024,
        status: "completed".to_string(),
        checksum_verified: false,
        retry_count: 0,
        error_message: None,
        updated_at: "2026-12-03T00:00:00Z".to_string(),
    }];
    db.create_transfer_with_items(&transfer, &items).unwrap();

    let executor = Arc::new(MigrationExecutor::new(
        Arc::clone(&db),
        creds,
        registry,
        rclone,
    ));
    let queue = TransferQueue::new(Arc::clone(&db), executor, 2);
    let recovered = queue.recover_on_startup().unwrap();
    assert_eq!(recovered, 1);

    let reloaded = db.get_transfer("tx-interrupt").unwrap();
    assert_eq!(reloaded.status, "paused");
    assert_eq!(reloaded.transferred_bytes, 1024);
}

#[test]
fn redaction_strips_all_secret_fields() {
    let raw = "access_token=abc\nrefresh_token=def\nclient_secret=ghi\npassword=jkl";
    let clean = redact_sensitive(raw);
    for secret in ["abc", "def", "ghi", "jkl"] {
        assert!(!clean.contains(secret));
    }
}

#[tokio::test]
async fn local_rclone_list_plan_copy_and_verify_sizes_match() {
    let rclone = Arc::new(RcloneProcessManager::discover());
    if rclone.binary_path().is_none() {
        return;
    }

    let tmp = TempDir::new().unwrap();
    let src_dir = tmp.path().join("src");
    let dst_dir = tmp.path().join("dst");
    fs::create_dir_all(src_dir.join("nested")).unwrap();
    fs::create_dir_all(&dst_dir).unwrap();
    fs::write(src_dir.join("alpha.txt"), b"alpha-12345").unwrap();
    fs::write(src_dir.join("nested/beta.bin"), b"beta-payload-987654").unwrap();

    let src_section = format!(
        "[local_src]\ntype = alias\nremote = {}\n",
        src_dir.display()
    );
    let dst_section = format!(
        "[local_dst]\ntype = alias\nremote = {}\n",
        dst_dir.display()
    );

    let top_page = rclone_list_items(&rclone, &src_section, "local_src", "/")
        .await
        .expect("single-folder list should succeed");
    assert_eq!(top_page.items.len(), 2);

    let src_recursive = rclone_list_recursive(&rclone, &src_section, "local_src", "/")
        .await
        .expect("recursive source list should succeed");
    let dst_recursive = rclone_list_recursive(&rclone, &dst_section, "local_dst", "/")
        .await
        .expect("recursive destination list should succeed");

    let preview = build_plan_from_items(
        &src_recursive.items,
        &dst_recursive.items,
        MigrationConflictPolicy::Skip,
    );
    assert_eq!(preview.total_files, 2);
    assert_eq!(preview.total_bytes, 11 + 19);

    let cfg = EphemeralConfigFile::create(&format!("{src_section}{dst_section}")).unwrap();
    let copy_args = build_copy_args("local_src:", "local_dst:", MigrationConflictPolicy::Skip, 2);
    let (_tx, cancel_rx) = watch::channel(false);
    rclone
        .run_streaming_with_config(&cfg, RcloneSubcommand::Copy, &copy_args, cancel_rx, |_| {})
        .await
        .expect("local copy should succeed");

    assert_eq!(fs::metadata(dst_dir.join("alpha.txt")).unwrap().len(), 11);
    assert_eq!(
        fs::metadata(dst_dir.join("nested/beta.bin")).unwrap().len(),
        19
    );
}

#[tokio::test]
async fn failing_rclone_call_returns_error_never_empty_list() {
    let rclone = Arc::new(RcloneProcessManager::discover());
    if rclone.binary_path().is_none() {
        return;
    }

    let err = rclone_list_items(&rclone, "[other]\ntype = local\n", "missing_remote", "/")
        .await
        .expect_err("nonexistent remote must return Err, not an empty list");
    assert!(!err.to_string().trim().is_empty());
}

#[test]
fn missing_destination_treated_as_empty_only_for_dir_not_found() {
    let dir_not_found = AppError::Rclone("Rclone exited with 3: directory not found".to_string());
    assert!(is_rclone_dir_not_found(&dir_not_found, "/Backups"));
    assert!(!is_rclone_dir_not_found(&dir_not_found, "/"));

    let rate_limit = AppError::Rclone("403 RATE_LIMIT_EXCEEDED".to_string());
    assert!(!is_rclone_dir_not_found(&rate_limit, "/Backups"));

    let auth_err = AppError::Rclone("401 Unauthorized: invalid_grant".to_string());
    assert!(!is_rclone_dir_not_found(&auth_err, "/Backups"));
}
