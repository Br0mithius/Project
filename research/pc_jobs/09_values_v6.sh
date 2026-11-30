# Card values re-measured with the new bot defaults (power-up wait, own wipe losses 3x) and
# against the re-tuned field: league decks and the Thanos host, then both pools.
D=league_data/decks
./target/release/examples/measure_all run 1500 "$OUT/all" --league --host "$D/Brom - Thanos Session 5 (tested).txt" "$D/Brom - Thanos Session 5 (tested).txt" $D/Drake.txt $D/Will.txt $D/JD.txt | tail -5
./target/release/examples/measure_pool run "$D/Brom - Thanos Session 5 (tested).txt" 6000 "$OUT/pool5" | tail -2
./target/release/examples/measure_pool run6 "$D/Brom - Thanos Session 6 singleton (tested).txt" 6000 "$OUT/pool6" | tail -2
