//! Server-side sync engine. `yrs` integration comes next.
//!
//! Policy & scenarios: `docs/sync.md`, `docs/sync-testing.md`.

/// Placeholder so the crate typechecks before CRDT work lands.
pub fn sync_crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// Well-known tree doc id (must match protocol `TREE_DOC_ID`).
pub const TREE_DOC_ID: &str = ".";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_nonempty() {
        assert!(!sync_crate_version().is_empty());
    }

    #[test]
    fn tree_doc_id_is_dot() {
        assert_eq!(TREE_DOC_ID, ".");
    }
}
