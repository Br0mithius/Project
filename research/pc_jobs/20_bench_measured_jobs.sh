# Builder variant 64: in control plans (Thanos, Storm, Jennifer Walters), a card measured
# clearly above a vanilla 3-drop counts as doing a job, so the build may take it (Rage into
# the Valley, She-Hulk, Rapid Rescue, Beorn's Hospitality were kept out). The benchmark
# panel (44 decks, 2,000 games) on two sets of pools and games, to see it hurts no deck.
./target/release/examples/builder_bench run 2000 64 2>&1 | tee "$OUT/bench1.txt" | tail -6
BENCH_SEED=2 ./target/release/examples/builder_bench run 2000 64 2>&1 | tee "$OUT/bench2.txt" | tail -6
