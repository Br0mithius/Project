# Every trade-pool rare and mythic, the trade-pool commons/uncommons screened so far, and
# the shop and skill-tree items, in both Thanos lists on the corrected simulator (both
# bot audits of 1 Dec), with a blank Plains as baseline. 6,000 paired games each (about
# two hours). Lands go in for a Plains.
mapfile -t C < <(tr -d "\r" < research/pc_jobs/trade_all_candidates.txt)
D=league_data/decks
SEED=8001 ./target/release/examples/slot_test run "$D/Brom - Thanos Session 5 (tested).txt" "Thought Vessel" 6000 "${C[@]}" > "$OUT/s5.txt"
tail -2 "$OUT/s5.txt"
SEED=8002 ./target/release/examples/slot_test run6 "$D/Brom - Thanos Session 6 singleton (tested).txt" "HULK SMASH!" 6000 "${C[@]}" > "$OUT/s6.txt"
tail -2 "$OUT/s6.txt"
