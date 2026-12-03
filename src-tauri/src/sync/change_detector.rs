use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::db::SyncBaselineEntry;
use crate::providers::CloudItem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    NewAtSource,
    ModifiedAtSource,
    DeletedAtSource,
    NewAtDestination,
    ModifiedAtDestination,
    DeletedAtDestination,
    Conflict,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedChange {
    pub relative_path: String,
    pub kind: ChangeKind,
    pub reason: String,
}

fn item_changed_from_baseline(
    item: &CloudItem,
    base_size: i64,
    base_mod: Option<&str>,
    base_hash: Option<&str>,
    timestamps_reliable: bool,
) -> bool {
    if item.size as i64 != base_size {
        return true;
    }
    if let (Some(curr_h), Some(b_h)) = (item.hash.as_deref(), base_hash) {
        return curr_h != b_h;
    }
    if timestamps_reliable {
        if let (Some(curr_m), Some(b_m)) = (item.modified_at.as_deref(), base_mod) {
            return curr_m != b_m;
        }
    }
    false
}

/// Compares current source & destination listings against the persisted synchronization baseline.
/// Never silently propagates deletions; marks ambiguous or dual-modified items as `Conflict`.
pub fn detect_changes(
    baseline: &[SyncBaselineEntry],
    source_items: &[CloudItem],
    destination_items: &[CloudItem],
    timestamps_reliable: bool,
) -> Vec<DetectedChange> {
    let base_map: HashMap<&str, &SyncBaselineEntry> = baseline
        .iter()
        .map(|b| (b.relative_path.as_str(), b))
        .collect();
    let src_map: HashMap<&str, &CloudItem> = source_items
        .iter()
        .filter(|i| !i.is_dir)
        .map(|i| (i.path.as_str(), i))
        .collect();
    let dst_map: HashMap<&str, &CloudItem> = destination_items
        .iter()
        .filter(|i| !i.is_dir)
        .map(|i| (i.path.as_str(), i))
        .collect();

    let mut all_paths: HashSet<&str> = HashSet::new();
    all_paths.extend(base_map.keys().copied());
    all_paths.extend(src_map.keys().copied());
    all_paths.extend(dst_map.keys().copied());

    let mut changes = Vec::new();
    let mut sorted_paths: Vec<&str> = all_paths.into_iter().collect();
    sorted_paths.sort_unstable();

    for path in sorted_paths {
        let base = base_map.get(path).copied();
        let src = src_map.get(path).copied();
        let dst = dst_map.get(path).copied();

        match (base, src, dst) {
            (None, Some(_), None) => changes.push(DetectedChange {
                relative_path: path.to_string(),
                kind: ChangeKind::NewAtSource,
                reason: "New file added at source".to_string(),
            }),
            (None, None, Some(_)) => changes.push(DetectedChange {
                relative_path: path.to_string(),
                kind: ChangeKind::NewAtDestination,
                reason: "New file added at destination".to_string(),
            }),
            (None, Some(s), Some(d)) => {
                let same_size = s.size == d.size;
                let same_hash = s.hash.is_some() && s.hash == d.hash;
                if !(same_size && same_hash) {
                    changes.push(DetectedChange {
                        relative_path: path.to_string(),
                        kind: ChangeKind::Conflict,
                        reason: "File exists on both sides without a shared baseline".to_string(),
                    });
                }
            }
            (Some(_), None, Some(_)) => changes.push(DetectedChange {
                relative_path: path.to_string(),
                kind: ChangeKind::DeletedAtSource,
                reason: "Removed from source since baseline (deletion protected)".to_string(),
            }),
            (Some(_), Some(_), None) => changes.push(DetectedChange {
                relative_path: path.to_string(),
                kind: ChangeKind::DeletedAtDestination,
                reason: "Removed from destination since baseline (deletion protected)".to_string(),
            }),
            (Some(b), Some(s), Some(d)) => {
                let src_changed = item_changed_from_baseline(
                    s,
                    b.size_bytes,
                    b.source_modified_at.as_deref(),
                    b.source_hash.as_deref(),
                    timestamps_reliable,
                );
                let dst_changed = item_changed_from_baseline(
                    d,
                    b.size_bytes,
                    b.destination_modified_at.as_deref(),
                    b.destination_hash.as_deref(),
                    timestamps_reliable,
                );
                match (src_changed, dst_changed) {
                    (true, true) => changes.push(DetectedChange {
                        relative_path: path.to_string(),
                        kind: ChangeKind::Conflict,
                        reason: "Modified on both source and destination since last baseline"
                            .to_string(),
                    }),
                    (true, false) => changes.push(DetectedChange {
                        relative_path: path.to_string(),
                        kind: ChangeKind::ModifiedAtSource,
                        reason: "Modified at source since last baseline".to_string(),
                    }),
                    (false, true) => changes.push(DetectedChange {
                        relative_path: path.to_string(),
                        kind: ChangeKind::ModifiedAtDestination,
                        reason: "Modified at destination since last baseline".to_string(),
                    }),
                    (false, false) => {}
                }
            }
            (None, None, None) | (Some(_), None, None) => {}
        }
    }

    changes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, size: u64, hash: Option<&str>) -> CloudItem {
        CloudItem {
            id: path.to_string(),
            name: path.trim_start_matches('/').to_string(),
            path: path.to_string(),
            is_dir: false,
            size,
            modified_at: Some("2026-12-03T00:00:00Z".to_string()),
            mime_type: None,
            hash: hash.map(String::from),
        }
    }

    fn baseline_entry(path: &str, size: i64, hash: &str) -> SyncBaselineEntry {
        SyncBaselineEntry {
            id: "b1".to_string(),
            profile_id: "p1".to_string(),
            relative_path: path.to_string(),
            size_bytes: size,
            source_modified_at: Some("2026-12-03T00:00:00Z".to_string()),
            destination_modified_at: Some("2026-12-03T00:00:00Z".to_string()),
            source_hash: Some(hash.to_string()),
            destination_hash: Some(hash.to_string()),
            updated_at: "2026-12-03T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn detects_new_modified_deleted_and_dual_conflict_changes() {
        let baseline = vec![
            baseline_entry("/same.txt", 10, "h1"),
            baseline_entry("/conflict.txt", 10, "h2"),
            baseline_entry("/deleted.txt", 10, "h3"),
        ];
        let src = vec![
            item("/same.txt", 10, Some("h1")),
            item("/conflict.txt", 20, Some("h2-src")),
            item("/added.txt", 5, Some("h4")),
        ];
        let dst = vec![
            item("/same.txt", 10, Some("h1")),
            item("/conflict.txt", 30, Some("h2-dst")),
            item("/deleted.txt", 10, Some("h3")),
        ];

        let changes = detect_changes(&baseline, &src, &dst, true);
        assert_eq!(changes.len(), 3);
        assert!(changes
            .iter()
            .any(|c| c.relative_path == "/added.txt" && c.kind == ChangeKind::NewAtSource));
        assert!(changes
            .iter()
            .any(|c| c.relative_path == "/conflict.txt" && c.kind == ChangeKind::Conflict));
        assert!(changes
            .iter()
            .any(|c| c.relative_path == "/deleted.txt" && c.kind == ChangeKind::DeletedAtSource));
    }
}
