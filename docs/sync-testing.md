# Sync testing & benchmarks

Design targets for Phase 2. Harnesses land with the `yrs` engine — this file is the checklist.

## Property / fuzz scenarios

| ID | Scenario | Expect |
| --- | --- | --- |
| P1 | Dual insert same offset | Identical text on all peers |
| P2 | 3-peer interleaved insert/delete | Convergence |
| P3 | Offline edit + reconnect catch-up | Convergence via step1/step2 |
| P4 | Rename vs delete same path | Deterministic tree + optional `tree.conflict` |
| P5 | Dual create same path | Conflict visibility or single node + notice |
| P6 | Viewer `sync.update` | `forbidden` |
| P7 | File over size cap | Not in CRDT; tree marks `lock` / `skip` |

## Latency benchmarks

| ID | Setup | Target |
| --- | --- | --- |
| B1 | N=8, one file, localhost fan-out | p95 ≤ 80ms origin→peer apply |
| B2 | N=16, one file, localhost | p95 ≤ 150ms |
| B3 | Cold join 1 MiB text | p95 ≤ 500ms catch-up |

Record machine, commit, and N in each run. Prefer Criterion (Rust) benches under `packages/sync/benches/` when code exists.
