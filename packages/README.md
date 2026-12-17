# packages/

Shared libraries. Nothing here is a deployable process by itself.

| Package | Role |
| --- | --- |
| [`protocol`](./protocol/) | Wire types, schemas, versioning |
| [`sync`](./sync/) | Document + filesystem tree sync (CRDT layer) |
| [`client`](./client/) | Session SDK used by every editor adapter |
| [`shared`](./shared/) | Small cross-cutting helpers |
