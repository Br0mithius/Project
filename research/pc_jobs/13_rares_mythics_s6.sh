# Every rare and mythic in the trade pool (30 Nov), in the Session 6 singleton list: spells
# in the weakest slot, lands in place of a Plains. 8,000 paired games each.
mapfile -t C < <(tr -d "\r" < research/pc_jobs/trade_rares_mythics.txt)
mapfile -t L < <(tr -d "\r" < research/pc_jobs/trade_rare_lands.txt | sed 's/^/Plains>/')
SEED=2101 ./target/release/examples/slot_test run6 "league_data/decks/Brom - Thanos Session 6 singleton (tested).txt" "HULK SMASH!" 8000 "${C[@]}" "${L[@]}" > "$OUT/result.txt"
tail -3 "$OUT/result.txt"
