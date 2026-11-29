# Session 5 list: is Thor Odinson the weak slot? Fresh games, 60,000 each.
SEED=9001 ./target/release/examples/slot_test run "league_data/decks/Brom - Thanos Session 5 (tested).txt" "Thor Odinson" 60000 "Doc Samson, Super Psychiatrist" "Stony-Voiced Goblins" "Iron Man, Master of Machines" "Pet Avengers" | tee "$OUT/result.txt"
