# Sync testing & benchmarks

Harnesses live in `packages/sync` (`cargo test -p lobby-sync`, `cargo bench -p lobby-sync`).

## Property / fuzz scenarios

| ID | Scenario | Status |
| --- | --- | --- |
| P1 | Dual insert same offset → identical text | `docs` unit test |
| P2 | 3-peer interleaved insert/delete → convergence | `docs` unit test |
| P3 | Offline edit + step1/step2 catch-up | `docs` unit test |
| P4 | Rename vs delete same path → conflict | `tree` unit test |
| P5 | Dual create same path → `SamePath` conflict | `tree` unit test |
| P6 | Viewer `sync.update` → `forbidden` | Enforced in `lobby-server` ws handler |
| P7 | Skip/lock blocked docs reject CRDT | `docs` unit test + tree `syncMode` |

## Latency benchmarks

| ID | Setup | Harness |
| --- | --- | --- |
| B1 | Apply one update to 8 replicas | `sync_bench` `B1_apply_update_8_replicas` |
| B2 | (extend B1 with N=16 as needed) | same bench, change N |
| B3 | Cold join ~1 MiB catch-up | `B3_catchup_1MiB_step2` |

Targets (from design): B1 p95 ≤ 80ms localhost end-to-end is **product** latency (needs live server+clients). These Criterion benches measure **engine** cost only — record machine/commit when comparing.

```bash
cargo test -p lobby-sync
cargo bench -p lobby-sync
```
