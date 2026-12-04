use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::providers::{CloudItem, ListPage};
use crate::rclone::{EphemeralConfigFile, RcloneProcessManager, RcloneSubcommand};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RcloneListItem {
    #[serde(default)]
    id: String,
    name: String,
    path: String,
    is_dir: bool,
    #[serde(default)]
    size: i64,
    mod_time: Option<String>,
    mime_type: Option<String>,
    #[serde(default)]
    hashes: HashMap<String, String>,
}

pub fn format_remote_target(remote_name: &str, folder_path: &str) -> AppResult<String> {
    let trimmed = folder_path.trim().trim_start_matches('/');
    RcloneProcessManager::validate_remote_path(trimmed)?;
    if trimmed.is_empty() {
        Ok(format!("{remote_name}:"))
    } else {
        Ok(format!("{remote_name}:{trimmed}"))
    }
}

pub async fn rclone_list_items(
    rclone: &Arc<RcloneProcessManager>,
    remote_section: &str,
    remote_name: &str,
    folder_path: &str,
) -> AppResult<ListPage> {
    rclone_list_items_opts(rclone, remote_section, remote_name, folder_path, false).await
}

pub async fn rclone_list_recursive(
    rclone: &Arc<RcloneProcessManager>,
    remote_section: &str,
    remote_name: &str,
    folder_path: &str,
) -> AppResult<ListPage> {
    rclone_list_items_opts(rclone, remote_section, remote_name, folder_path, true).await
}

async fn rclone_list_items_opts(
    rclone: &Arc<RcloneProcessManager>,
    remote_section: &str,
    remote_name: &str,
    folder_path: &str,
    recursive: bool,
) -> AppResult<ListPage> {
    let cfg = EphemeralConfigFile::create(remote_section)?;
    let target = format_remote_target(remote_name, folder_path)?;
    // WHY: Passing --fast-list on single-folder lsjson causes Google Drive to recursively list
    // the entire drive, triggering 403 RATE_LIMIT_EXCEEDED on Rclone's shared OAuth client.
    // Bounding low-level retries ensures rate-limit/auth errors surface immediately instead of
    // hanging past the 30s command timeout.
    let mut args = vec![
        target,
        "--hash".to_string(),
        "--low-level-retries".to_string(),
        "2".to_string(),
        "--retries".to_string(),
        "1".to_string(),
    ];
    if recursive {
        args.push("--fast-list".to_string());
        args.push("--recursive".to_string());
        args.push("--files-only".to_string());
    }

    let stdout = rclone
        .run_with_config(
            &cfg,
            RcloneSubcommand::ListJson,
            &args,
            Duration::from_secs(if recursive { 90 } else { 30 }),
        )
        .await?;

    let raw_items: Vec<RcloneListItem> = serde_json::from_str(&stdout)
        .map_err(|e| AppError::Rclone(format!("Failed to parse rclone lsjson output: {e}")))?;

    let items = raw_items
        .into_iter()
        .map(|raw| {
            let hash = raw
                .hashes
                .get("sha256")
                .or_else(|| raw.hashes.get("sha1"))
                .or_else(|| raw.hashes.get("md5"))
                .cloned();
            CloudItem {
                id: if raw.id.is_empty() {
                    raw.path.clone()
                } else {
                    raw.id
                },
                name: raw.name,
                path: format!("/{}", raw.path.trim_start_matches('/')),
                is_dir: raw.is_dir,
                size: raw.size.max(0) as u64,
                modified_at: raw.mod_time,
                mime_type: raw.mime_type,
                hash,
            }
        })
        .collect();

    Ok(ListPage {
        items,
        next_cursor: None,
    })
}

pub async fn rclone_get_metadata(
    rclone: &Arc<RcloneProcessManager>,
    remote_section: &str,
    remote_name: &str,
    item_path: &str,
) -> AppResult<CloudItem> {
    let cfg = EphemeralConfigFile::create(remote_section)?;
    let target = format_remote_target(remote_name, item_path)?;
    let args = vec![target, "--stat".to_string(), "--hash".to_string()];

    let stdout = rclone
        .run_with_config(
            &cfg,
            RcloneSubcommand::ListJson,
            &args,
            Duration::from_secs(20),
        )
        .await?;

    let raw: RcloneListItem = serde_json::from_str(&stdout)
        .map_err(|e| AppError::Rclone(format!("Failed to parse rclone stat output: {e}")))?;

    let hash = raw
        .hashes
        .get("sha256")
        .or_else(|| raw.hashes.get("sha1"))
        .or_else(|| raw.hashes.get("md5"))
        .cloned();

    Ok(CloudItem {
        id: if raw.id.is_empty() {
            raw.path.clone()
        } else {
            raw.id
        },
        name: raw.name,
        path: format!("/{}", raw.path.trim_start_matches('/')),
        is_dir: raw.is_dir,
        size: raw.size.max(0) as u64,
        modified_at: raw.mod_time,
        mime_type: raw.mime_type,
        hash,
    })
}

pub async fn rclone_create_folder(
    rclone: &Arc<RcloneProcessManager>,
    remote_section: &str,
    remote_name: &str,
    folder_path: &str,
) -> AppResult<CloudItem> {
    let cfg = EphemeralConfigFile::create(remote_section)?;
    let target = format_remote_target(remote_name, folder_path)?;
    rclone
        .run_with_config(
            &cfg,
            RcloneSubcommand::Mkdir,
            &[target],
            Duration::from_secs(20),
        )
        .await?;

    rclone_get_metadata(rclone, remote_section, remote_name, folder_path).await
}
