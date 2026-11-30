# Trade-pool cards found by the 661-card scan, confirmed on fresh games in both lists
# (20,000 each), with the earlier finds alongside for a like-for-like ranking.
C=("Confiscate" "Too Evil to Stay Dead" "Self-Reflection" "Think Twice" "Fellwar Stone" "Taskmaster, Mercenary Mimic" "Gathering of Darkness" "Dragonmaster Outcast" "Helpful Hunter" "Hero in Training" "White Widow, Free Agent" "Reverent Howl" "Sanguine Indulgence" "Plunder the Trollshaws" "Decoy Ploy" "Call Damage Control" "River's Rebuke" "Mazemind Tome" "Smaug, Wicked Worm" "Drogskol Reaver" "Finale of Revelation" "Head of the Hunt")
D=league_data/decks
SEED=2201 ./target/release/examples/slot_test run "$D/Brom - Thanos Session 5 (tested).txt" "Thought Vessel" 20000 "${C[@]}" | tee "$OUT/s5.txt"
SEED=2202 ./target/release/examples/slot_test run6 "$D/Brom - Thanos Session 6 singleton (tested).txt" "HULK SMASH!" 20000 "${C[@]}" | tee "$OUT/s6.txt"
