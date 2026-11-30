# Stony-Voiced Goblins for Thor Odinson, both lists: fresh games (another seed), 60,000 each,
# with the second copy for the Session 5 list and the runner-up swaps for comparison.
D=league_data/decks
SEED=4242 ./target/release/examples/slot_test run "$D/Brom - Thanos Session 5 (tested).txt" "Thor Odinson" 60000 "Stony-Voiced Goblins" "Thor Odinson>Stony-Voiced Goblins|Panther Pounce>Stony-Voiced Goblins" "Thor Odinson>Stony-Voiced Goblins|Thought Vessel>Stony-Voiced Goblins" | tee "$OUT/s5.txt"
SEED=4243 ./target/release/examples/slot_test run6 "$D/Brom - Thanos Session 6 singleton (tested).txt" "Thor Odinson" 60000 "Stony-Voiced Goblins" "Rage into the Valley" "Thor Odinson>Stony-Voiced Goblins|Iron Man, Master of Machines>Rage into the Valley" | tee "$OUT/s6.txt"
