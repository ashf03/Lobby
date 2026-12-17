use criterion::{criterion_group, criterion_main, Criterion};
use lobby_sync::DocStore;

fn bench_catchup_1mib(c: &mut Criterion) {
    let mut server = DocStore::with_limits(2_000_000, 2_000_000);
    // ~1 MiB of text via repeated inserts (chunked to keep updates sane).
    let chunk = "x".repeat(4096);
    let mut offset = 0u32;
    for _ in 0..(1_048_576 / 4096) {
        let _ = server
            .local_insert_b64("big.txt", offset, &chunk)
            .expect("insert");
        offset += 4096;
    }

    c.bench_function("B3_catchup_1MiB_step2", |b| {
        b.iter(|| {
            let mut late = DocStore::with_limits(2_000_000, 2_000_000);
            let sv = late.encode_state_vector_b64("big.txt");
            let step2 = server.encode_catchup_b64("big.txt", &sv).unwrap();
            late.apply_update_b64("big.txt", &step2).unwrap();
        })
    });
}

fn bench_apply_fanout_sim(c: &mut Criterion) {
    // Simulates N peers applying one origin update (server apply cost × N is client-side;
    // here we measure server apply + encode catch-up style work).
    let mut origin = DocStore::default();
    let update = origin.local_insert_b64("f.txt", 0, "hello").unwrap();

    c.bench_function("B1_apply_update_8_replicas", |b| {
        b.iter(|| {
            let mut replicas: Vec<_> = (0..8).map(|_| DocStore::default()).collect();
            for r in &mut replicas {
                r.apply_update_b64("f.txt", &update).unwrap();
            }
        })
    });
}

criterion_group!(benches, bench_catchup_1mib, bench_apply_fanout_sim);
criterion_main!(benches);
