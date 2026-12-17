use std::collections::HashMap;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use thiserror::Error;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{Doc, GetString, ReadTxn, StateVector, Text, Transact, Update};

/// Well-known tree doc id (must match `@lobby/protocol` `TREE_DOC_ID`).
pub const TREE_DOC_ID: &str = ".";

const DEFAULT_MAX_FILE_BYTES: usize = 1_048_576;
const DEFAULT_MAX_UPDATE_BYTES: usize = 512_000;

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("invalid base64")]
    BadBase64,
    #[error("update exceeds max size ({0} bytes)")]
    UpdateTooLarge(usize),
    #[error("failed to decode update: {0}")]
    DecodeUpdate(String),
    #[error("failed to decode state vector: {0}")]
    DecodeStateVector(String),
    #[error("failed to apply update: {0}")]
    Apply(String),
    #[error("document is locked (over size policy)")]
    Locked,
    #[error("document is skipped (binary policy)")]
    Skipped,
}

/// In-memory yrs documents keyed by `docId` (workspace path, or `"."` for tree).
pub struct DocStore {
    docs: HashMap<String, Doc>,
    /// Paths marked lock/skip — CRDT updates rejected.
    blocked: HashMap<String, BlockReason>,
    max_file_bytes: usize,
    max_update_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockReason {
    Lock,
    Skip,
}

impl Default for DocStore {
    fn default() -> Self {
        Self::with_limits(DEFAULT_MAX_FILE_BYTES, DEFAULT_MAX_UPDATE_BYTES)
    }
}

impl DocStore {
    pub fn with_limits(max_file_bytes: usize, max_update_bytes: usize) -> Self {
        let mut store = Self {
            docs: HashMap::new(),
            blocked: HashMap::new(),
            max_file_bytes,
            max_update_bytes,
        };
        store.ensure_doc(TREE_DOC_ID);
        store
    }

    pub fn max_file_bytes(&self) -> usize {
        self.max_file_bytes
    }

    pub fn mark_blocked(&mut self, doc_id: &str, reason: BlockReason) {
        self.blocked.insert(doc_id.to_string(), reason);
        self.docs.remove(doc_id);
    }

    pub fn is_blocked(&self, doc_id: &str) -> Option<BlockReason> {
        self.blocked.get(doc_id).copied()
    }

    fn ensure_doc(&mut self, doc_id: &str) -> &Doc {
        self.docs
            .entry(doc_id.to_string())
            .or_insert_with(Doc::new)
    }

    /// Apply a base64 Yjs/yrs update.
    pub fn apply_update_b64(&mut self, doc_id: &str, update_b64: &str) -> Result<(), SyncError> {
        if let Some(reason) = self.is_blocked(doc_id) {
            return Err(match reason {
                BlockReason::Lock => SyncError::Locked,
                BlockReason::Skip => SyncError::Skipped,
            });
        }
        let raw = B64.decode(update_b64).map_err(|_| SyncError::BadBase64)?;
        if raw.len() > self.max_update_bytes {
            return Err(SyncError::UpdateTooLarge(raw.len()));
        }
        let update =
            Update::decode_v1(&raw).map_err(|e| SyncError::DecodeUpdate(e.to_string()))?;
        let doc = self.ensure_doc(doc_id);
        {
            let mut txn = doc.transact_mut();
            txn.apply_update(update)
                .map_err(|e| SyncError::Apply(e.to_string()))?;
        }

        if doc_id != TREE_DOC_ID {
            if let Some(len) = self.text_len(doc_id) {
                if len > self.max_file_bytes {
                    self.mark_blocked(doc_id, BlockReason::Lock);
                    return Err(SyncError::Locked);
                }
            }
        }
        Ok(())
    }

    /// `sync.step1` → `sync.step2` update (base64) for the peer's state vector.
    pub fn encode_catchup_b64(
        &mut self,
        doc_id: &str,
        state_vector_b64: &str,
    ) -> Result<String, SyncError> {
        if let Some(reason) = self.is_blocked(doc_id) {
            return Err(match reason {
                BlockReason::Lock => SyncError::Locked,
                BlockReason::Skip => SyncError::Skipped,
            });
        }
        let sv_raw = B64
            .decode(state_vector_b64)
            .map_err(|_| SyncError::BadBase64)?;
        let sv = StateVector::decode_v1(&sv_raw)
            .map_err(|e| SyncError::DecodeStateVector(e.to_string()))?;
        let doc = self.ensure_doc(doc_id);
        let txn = doc.transact();
        let update = txn.encode_state_as_update_v1(&sv);
        Ok(B64.encode(update))
    }

    pub fn encode_state_vector_b64(&mut self, doc_id: &str) -> String {
        let doc = self.ensure_doc(doc_id);
        let txn = doc.transact();
        B64.encode(txn.state_vector().encode_v1())
    }

    /// Read text from the `"content"` type (tests / inspections).
    pub fn text_content(&self, doc_id: &str) -> Option<String> {
        let doc = self.docs.get(doc_id)?;
        let txn = doc.transact();
        let text = txn.get_text("content")?;
        Some(text.get_string(&txn))
    }

    fn text_len(&self, doc_id: &str) -> Option<usize> {
        self.text_content(doc_id).map(|s| s.len())
    }

    /// Local insert into `content` text. Returns the update as base64 (already applied locally).
    pub fn local_insert_b64(
        &mut self,
        doc_id: &str,
        index: u32,
        chunk: &str,
    ) -> Result<String, SyncError> {
        let doc = self.ensure_doc(doc_id);
        let text = doc.get_or_insert_text("content");
        let mut txn = doc.transact_mut();
        text.insert(&mut txn, index, chunk);
        let update = txn.encode_update_v1();
        Ok(B64.encode(update))
    }

    pub fn doc_count(&self) -> usize {
        self.docs.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p1_dual_insert_same_offset_converges() {
        let mut a = DocStore::default();
        let mut b = DocStore::default();

        let ua = a.local_insert_b64("f.txt", 0, "A").unwrap();
        let ub = b.local_insert_b64("f.txt", 0, "B").unwrap();
        a.apply_update_b64("f.txt", &ub).unwrap();
        b.apply_update_b64("f.txt", &ua).unwrap();

        assert_eq!(a.text_content("f.txt"), b.text_content("f.txt"));
        let text = a.text_content("f.txt").unwrap();
        assert!(text.contains('A') && text.contains('B'));
    }

    #[test]
    fn p2_three_peer_interleaved_converges() {
        let mut a = DocStore::default();
        let mut b = DocStore::default();
        let mut c = DocStore::default();

        let u1 = a.local_insert_b64("f.txt", 0, "x").unwrap();
        b.apply_update_b64("f.txt", &u1).unwrap();
        c.apply_update_b64("f.txt", &u1).unwrap();

        let u2 = b.local_insert_b64("f.txt", 1, "y").unwrap();
        let u3 = c.local_insert_b64("f.txt", 1, "z").unwrap();
        a.apply_update_b64("f.txt", &u2).unwrap();
        a.apply_update_b64("f.txt", &u3).unwrap();
        b.apply_update_b64("f.txt", &u3).unwrap();
        c.apply_update_b64("f.txt", &u2).unwrap();

        assert_eq!(a.text_content("f.txt"), b.text_content("f.txt"));
        assert_eq!(b.text_content("f.txt"), c.text_content("f.txt"));
    }

    #[test]
    fn p3_offline_catchup_step1_step2() {
        let mut server = DocStore::default();
        let _ = server.local_insert_b64("a.rs", 0, "fn main() {}").unwrap();

        let mut late = DocStore::default();
        let sv = late.encode_state_vector_b64("a.rs");
        let step2 = server.encode_catchup_b64("a.rs", &sv).unwrap();
        late.apply_update_b64("a.rs", &step2).unwrap();

        assert_eq!(
            late.text_content("a.rs").unwrap(),
            server.text_content("a.rs").unwrap()
        );
    }

    #[test]
    fn p7_mark_skip_rejects_updates() {
        let mut s = DocStore::default();
        s.mark_blocked("bin.dat", BlockReason::Skip);
        let u = DocStore::default()
            .local_insert_b64("bin.dat", 0, "nope")
            .unwrap();
        assert!(matches!(
            s.apply_update_b64("bin.dat", &u),
            Err(SyncError::Skipped)
        ));
    }
}
