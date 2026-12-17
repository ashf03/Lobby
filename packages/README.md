# packages/

Shared libraries. Nothing here is a deployable process by itself.

| Package | Role |
| --- | --- |
| [`protocol`](./protocol/) | Wire types, schemas, versioning |
| [`sync`](./sync/) | CRDT layer — Rust/`yrs` on server, Yjs on TS clients |
| [`client`](./client/) | TS session SDK (VS Code); other editors use the wire protocol |
| [`shared`](./shared/) | Small TS-side helpers |
