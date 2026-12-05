# Every unowned card at or above a plain 3-drop (research/pc_jobs/unowned_candidates.txt)
# in the Session 6 list on the corrected simulator, 6,000 paired games each (about four
# hours; leave the PC on overnight for this one, or stop it with Ctrl+C - finished jobs
# are already pushed).
mapfile -t C < <(tr -d "\r" < research/pc_jobs/unowned_candidates.txt)
SEED=8003 ./target/release/examples/slot_test run6 "league_data/decks/Brom - Thanos Session 6 singleton (tested).txt" "HULK SMASH!" 6000 "${C[@]}" > "$OUT/result.txt"
tail -3 "$OUT/result.txt"
