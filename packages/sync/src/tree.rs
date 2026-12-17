use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Matches `@lobby/protocol` tree types.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileSyncMode {
    Crdt,
    Lock,
    Skip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeEntryKind {
    File,
    Dir,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeOpKind {
    Create,
    Delete,
    Rename,
    Move,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeOp {
    pub kind: TreeOpKind,
    pub path: String,
    #[serde(default, rename = "toPath")]
    pub to_path: Option<String>,
    #[serde(default, rename = "entryKind")]
    pub entry_kind: Option<TreeEntryKind>,
    #[serde(default, rename = "syncMode")]
    pub sync_mode: Option<FileSyncMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TreeConflictReason {
    SamePath,
    TypeMismatch,
    RenameDelete,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TreeConflict {
    pub path: String,
    pub reason: TreeConflictReason,
    #[serde(default, rename = "participantIds")]
    pub participant_ids: Vec<String>,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Debug, Clone)]
struct Entry {
    kind: TreeEntryKind,
    sync_mode: FileSyncMode,
}

/// Directory index for conflict detection (alongside yrs tree doc).
#[derive(Default)]
pub struct TreeIndex {
    entries: HashMap<String, Entry>,
}

impl TreeIndex {
    pub fn get(&self, path: &str) -> Option<(TreeEntryKind, FileSyncMode)> {
        self.entries
            .get(path)
            .map(|e| (e.kind, e.sync_mode))
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Apply an op. On conflict, returns `Err(TreeConflict)` and leaves state unchanged.
    pub fn apply(
        &mut self,
        op: &TreeOp,
        participant_id: Option<&str>,
    ) -> Result<(), TreeConflict> {
        let pid = participant_id.map(|s| s.to_string()).into_iter().collect();
        match op.kind {
            TreeOpKind::Create => self.create(op, pid),
            TreeOpKind::Delete => self.delete(op, pid),
            TreeOpKind::Rename | TreeOpKind::Move => self.rename_or_move(op, pid),
        }
    }

    fn create(&mut self, op: &TreeOp, participant_ids: Vec<String>) -> Result<(), TreeConflict> {
        if self.entries.contains_key(&op.path) {
            return Err(TreeConflict {
                path: op.path.clone(),
                reason: TreeConflictReason::SamePath,
                participant_ids,
                message: Some("path already exists".into()),
            });
        }
        let kind = op.entry_kind.unwrap_or(TreeEntryKind::File);
        let sync_mode = op.sync_mode.unwrap_or(FileSyncMode::Crdt);
        self.entries.insert(
            op.path.clone(),
            Entry { kind, sync_mode },
        );
        Ok(())
    }

    fn delete(&mut self, op: &TreeOp, participant_ids: Vec<String>) -> Result<(), TreeConflict> {
        if self.entries.remove(&op.path).is_none() {
            // Idempotent delete of missing path — treat as conflict for visibility when racing rename.
            return Err(TreeConflict {
                path: op.path.clone(),
                reason: TreeConflictReason::RenameDelete,
                participant_ids,
                message: Some("delete target missing (possible rename race)".into()),
            });
        }
        // Drop children under this prefix for dirs.
        let prefix = format!("{}/", op.path.trim_end_matches('/'));
        self.entries.retain(|p, _| !p.starts_with(&prefix));
        Ok(())
    }

    fn rename_or_move(
        &mut self,
        op: &TreeOp,
        participant_ids: Vec<String>,
    ) -> Result<(), TreeConflict> {
        let Some(to) = op.to_path.as_ref() else {
            return Err(TreeConflict {
                path: op.path.clone(),
                reason: TreeConflictReason::Other,
                participant_ids,
                message: Some("rename/move requires toPath".into()),
            });
        };
        let Some(entry) = self.entries.remove(&op.path) else {
            return Err(TreeConflict {
                path: op.path.clone(),
                reason: TreeConflictReason::RenameDelete,
                participant_ids,
                message: Some("rename source missing".into()),
            });
        };
        if let Some(existing) = self.entries.get(to) {
            if existing.kind != entry.kind {
                // put back source
                self.entries.insert(op.path.clone(), entry);
                return Err(TreeConflict {
                    path: to.clone(),
                    reason: TreeConflictReason::TypeMismatch,
                    participant_ids,
                    message: Some("destination exists with different type".into()),
                });
            }
            self.entries.insert(op.path.clone(), entry);
            return Err(TreeConflict {
                path: to.clone(),
                reason: TreeConflictReason::SamePath,
                participant_ids,
                message: Some("destination already exists".into()),
            });
        }
        self.entries.insert(to.clone(), entry);
        // Move children
        let from_prefix = format!("{}/", op.path.trim_end_matches('/'));
        let to_prefix = format!("{}/", to.trim_end_matches('/'));
        let children: Vec<_> = self
            .entries
            .keys()
            .filter(|p| p.starts_with(&from_prefix))
            .cloned()
            .collect();
        for old in children {
            if let Some(e) = self.entries.remove(&old) {
                let rest = &old[from_prefix.len()..];
                let new_path = format!("{to_prefix}{rest}");
                self.entries.insert(new_path, e);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dual_create_same_path_conflicts() {
        let mut t = TreeIndex::default();
        let op = TreeOp {
            kind: TreeOpKind::Create,
            path: "a.txt".into(),
            to_path: None,
            entry_kind: Some(TreeEntryKind::File),
            sync_mode: Some(FileSyncMode::Crdt),
        };
        t.apply(&op, Some("p1")).unwrap();
        let err = t.apply(&op, Some("p2")).unwrap_err();
        assert_eq!(err.reason, TreeConflictReason::SamePath);
    }

    #[test]
    fn rename_vs_delete_conflict() {
        let mut t = TreeIndex::default();
        t.apply(
            &TreeOp {
                kind: TreeOpKind::Create,
                path: "a.txt".into(),
                to_path: None,
                entry_kind: Some(TreeEntryKind::File),
                sync_mode: None,
            },
            None,
        )
        .unwrap();
        t.apply(
            &TreeOp {
                kind: TreeOpKind::Delete,
                path: "a.txt".into(),
                to_path: None,
                entry_kind: None,
                sync_mode: None,
            },
            Some("p1"),
        )
        .unwrap();
        let err = t
            .apply(
                &TreeOp {
                    kind: TreeOpKind::Rename,
                    path: "a.txt".into(),
                    to_path: Some("b.txt".into()),
                    entry_kind: None,
                    sync_mode: None,
                },
                Some("p2"),
            )
            .unwrap_err();
        assert_eq!(err.reason, TreeConflictReason::RenameDelete);
    }
}
