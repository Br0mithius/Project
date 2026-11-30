# After Thor Odinson -> Stony-Voiced Goblins went into both lists (confirmed twice each):
# the next swaps on fresh games, 60,000 each, with the undo of the Goblins swap as a check.
D=league_data/decks
SEED=4242 ./target/release/examples/slot_test run "$D/Brom - Thanos Session 5 (tested).txt" "Panther Pounce" 60000 "Stony-Voiced Goblins" "Doc Samson, Super Psychiatrist" "Stony-Voiced Goblins>Thor Odinson" | tee "$OUT/s5.txt"
SEED=4243 ./target/release/examples/slot_test run6 "$D/Brom - Thanos Session 6 singleton (tested).txt" "Iron Man, Master of Machines" 60000 "Rage into the Valley" "Pet Avengers" "Stony-Voiced Goblins>Thor Odinson" | tee "$OUT/s6.txt"
