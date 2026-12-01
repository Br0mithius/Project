# Auto-build with no minimums at all (builder variant 256): with measured card values
# driving the build, Thanos's decks for both lists came out identical with and without the
# minimums (builder gate, 1 Dec). The 44-deck benchmark on two seeds shows whether any
# other commander needs them (on 29 Nov, before measured values led the build, no
# minimums lost 3.3 points: no locks got in).
./target/release/examples/builder_bench run 2000 256 2>&1 | tee "$OUT/bench1.txt" | tail -6
BENCH_SEED=2 ./target/release/examples/builder_bench run 2000 256 2>&1 | tee "$OUT/bench2.txt" | tail -6
