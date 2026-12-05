# Builder variants 64 + 128 together (measured cards count as doing a job; ramp minimum 4
# in control plans): the pair that brings Thanos's auto-build within 0.2 points of both
# tested lists (builder gate, 1 Dec). The 44-deck benchmark, two seeds.
./target/release/examples/builder_bench run 2000 192 2>&1 | tee "$OUT/bench1.txt" | tail -6
BENCH_SEED=2 ./target/release/examples/builder_bench run 2000 192 2>&1 | tee "$OUT/bench2.txt" | tail -6
