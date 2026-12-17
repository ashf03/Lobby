# lobby-sync

Server-side collaborative sync (**yrs**, Yjs-compatible).

| Piece | Role |
| --- | --- |
| `DocStore` | Per-`docId` yrs docs; `apply_update_b64`, `encode_catchup_b64` (step1→step2) |
| `TreeIndex` | Directory create/rename/delete/move + `tree.conflict` |
| `SessionSync` | Both, held on each in-memory room |

```bash
cargo test -p lobby-sync
cargo bench -p lobby-sync
```

Strategy: [`docs/sync.md`](../../docs/sync.md). Scenarios: [`docs/sync-testing.md`](../../docs/sync-testing.md).
