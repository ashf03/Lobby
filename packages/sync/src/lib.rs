//! Server-side sync engine using [`yrs`] (Yjs-compatible).
//!
//! Policy: `docs/sync.md`. Scenarios: `docs/sync-testing.md`.

mod docs;
mod tree;

pub use docs::{BlockReason, DocStore, SyncError, TREE_DOC_ID};
pub use tree::{
    FileSyncMode, TreeConflict, TreeConflictReason, TreeEntryKind, TreeIndex, TreeOp, TreeOpKind,
};

/// Crate version helper for the binary.
pub fn sync_crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Per-session sync state: yrs docs + directory tree index.
#[derive(Default)]
pub struct SessionSync {
    pub docs: DocStore,
    pub tree: TreeIndex,
}

impl SessionSync {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limits(max_file_bytes: usize, max_update_bytes: usize) -> Self {
        Self {
            docs: DocStore::with_limits(max_file_bytes, max_update_bytes),
            tree: TreeIndex::default(),
        }
    }
}
