# The confirmed trade picks bought together, in both Thanos lists on the current simulator
# (v8), to check the gains add up. 10,000 paired games each (about 2 hours in all).
# A: the two skill-tree lands for two Plains. B: A plus the best 8 VP spell. C: B plus a
# second pick.
D=league_data/decks
A="Plains>Exotic Orchard|Plains>Path of Ancestry"
SEED=8101 ./target/release/examples/slot_test run "$D/Brom - Thanos Session 5 (tested).txt" "Thought Vessel" 10000 \
  "$A" \
  "$A|Thought Vessel>Smaug, Wicked Worm" \
  "$A|Thought Vessel>Smaug, Wicked Worm|Web Up>Plunder the Trollshaws" > "$OUT/s5.txt"
tail -4 "$OUT/s5.txt"
SEED=8102 ./target/release/examples/slot_test run6 "$D/Brom - Thanos Session 6 singleton (tested).txt" "HULK SMASH!" 10000 \
  "$A" \
  "$A|HULK SMASH!>Mazemind Tome" \
  "$A|HULK SMASH!>Mazemind Tome|Thought Vessel>Plunder the Trollshaws" > "$OUT/s6.txt"
tail -4 "$OUT/s6.txt"
