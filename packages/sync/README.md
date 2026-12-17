# lobby-sync

Server-side collaborative sync (**yrs**, Yjs-compatible).

| Side | Stack |
| --- | --- |
| This crate / `apps/server` | Rust + `yrs` |
| `@lobby/client` | TypeScript + Yjs |

Strategy and topology: [`docs/sync.md`](../../docs/sync.md).

Editor adapters never import this crate; they speak `sync.update` on the wire (or use the TS client).
