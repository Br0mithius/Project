# Every card the owner does not own that measures at or above a plain 3-drop in the Thanos
# host (research/pc_jobs/unowned_candidates.txt), each tried in the Session 5 list's
# weakest slot: 6,000 paired games each (about three hours). Finds trade targets beyond the
# ones already screened; availability is checked afterwards.
mapfile -t C < <(tr -d "\r" < research/pc_jobs/unowned_candidates.txt)
SEED=2001 ./target/release/examples/slot_test run "league_data/decks/Brom - Thanos Session 5 (tested).txt" "Thought Vessel" 6000 "${C[@]}" > "$OUT/result.txt"
tail -3 "$OUT/result.txt"
