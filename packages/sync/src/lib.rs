//! Server-side sync engine. `yrs` integration comes next.

/// Placeholder so the crate typechecks before CRDT work lands.
pub fn sync_crate_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_is_nonempty() {
        assert!(!sync_crate_version().is_empty());
    }
}
