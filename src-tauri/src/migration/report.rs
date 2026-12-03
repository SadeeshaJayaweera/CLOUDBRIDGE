use serde::Serialize;

use crate::db::{DatabaseManager, TransferItemRecord, TransferRecord};
use crate::error::AppResult;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MigrationReport {
    pub transfer: TransferRecord,
    pub items: Vec<TransferItemRecord>,
    pub markdown: String,
}

pub fn format_report_markdown(transfer: &TransferRecord, items: &[TransferItemRecord]) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# CloudBridge Migration Report ({})\n\n",
        transfer.id
    ));
    out.push_str(&format!("- **Status:** {}\n", transfer.status));
    out.push_str(&format!("- **Source Path:** `{}`\n", transfer.source_path));
    out.push_str(&format!(
        "- **Destination Path:** `{}`\n",
        transfer.destination_path
    ));
    out.push_str(&format!(
        "- **Conflict Policy:** `{}`\n",
        transfer.conflict_policy
    ));
    out.push_str(&format!(
        "- **Files:** {}/{} completed ({} failed)\n",
        transfer.completed_files, transfer.total_files, transfer.failed_files
    ));
    out.push_str(&format!(
        "- **Bytes Transferred:** {} / {}\n",
        transfer.transferred_bytes, transfer.total_bytes
    ));
    if let Some(err) = &transfer.error_message {
        out.push_str(&format!("- **Error Details:** {err}\n"));
    }
    out.push_str("\n## File Items\n\n");
    if items.is_empty() {
        out.push_str("_No individual file items recorded._\n");
    } else {
        out.push_str("| Path | Size (B) | Status | Verified |\n| --- | ---: | --- | --- |\n");
        for item in items {
            out.push_str(&format!(
                "| `{}` | {} | {} | {} |\n",
                item.relative_path,
                item.size_bytes,
                item.status,
                if item.checksum_verified { "yes" } else { "no" }
            ));
        }
    }
    out
}

pub fn generate_migration_report(
    db: &DatabaseManager,
    transfer_id: &str,
) -> AppResult<MigrationReport> {
    let transfer = db.get_transfer(transfer_id)?;
    let items = db.list_transfer_items(transfer_id)?;
    let markdown = format_report_markdown(&transfer, &items);
    Ok(MigrationReport {
        transfer,
        items,
        markdown,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_markdown_report_without_secrets() {
        let transfer = TransferRecord {
            id: "tx-99".to_string(),
            source_account_id: "a1".to_string(),
            destination_account_id: "a2".to_string(),
            source_path: "/Docs".to_string(),
            destination_path: "/Backup".to_string(),
            conflict_policy: "skip".to_string(),
            status: "completed".to_string(),
            total_files: 1,
            completed_files: 1,
            failed_files: 0,
            total_bytes: 512,
            transferred_bytes: 512,
            error_message: None,
            created_at: "2026-12-03T00:00:00Z".to_string(),
            updated_at: "2026-12-03T00:01:00Z".to_string(),
            completed_at: Some("2026-12-03T00:01:00Z".to_string()),
        };
        let items = vec![TransferItemRecord {
            id: "i1".to_string(),
            transfer_id: "tx-99".to_string(),
            relative_path: "/Docs/notes.txt".to_string(),
            size_bytes: 512,
            transferred_bytes: 512,
            status: "completed".to_string(),
            checksum_verified: true,
            retry_count: 0,
            error_message: None,
            updated_at: "2026-12-03T00:01:00Z".to_string(),
        }];
        let md = format_report_markdown(&transfer, &items);
        assert!(md.contains("tx-99"));
        assert!(md.contains("/Docs/notes.txt"));
        assert!(md.contains("| yes |"));
    }
}
