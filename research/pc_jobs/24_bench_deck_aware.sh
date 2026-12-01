# Deck-aware card values (builder variant 512): measurements made with the deck's own
# commander lead, other decks' pull them only as far as the card really varies between
# decks (random effects). Pooling all decks let Tatyova's +0.4 drag Beorn's Hospitality
# down for Thanos (+1.96 / +1.55 in his lists). The 44-deck benchmark on two seeds.
./target/release/examples/builder_bench run 2000 512 2>&1 | tee "$OUT/bench1.txt" | tail -6
BENCH_SEED=2 ./target/release/examples/builder_bench run 2000 512 2>&1 | tee "$OUT/bench2.txt" | tail -6
