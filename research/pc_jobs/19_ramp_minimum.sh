# The deck builder's ramp minimum (8) for control-plan commanders: auto-built decks under
# lower ramp minimums played against the default build on the same games (quota_lab), for
# the three commanders the control plan leads, from the owner's Session 5 pool. About two
# hours. The builder gate on the cloud machine tests Thanos against the tested lists.
# (quota_lab's own default is 5,9,7,8; the app's auto-build uses 5,0,0,8: compare 6 and 4 with that row.)
for c in "Thanos, the Mad Titan" "Storm, Windrider" "Jennifer Walters"; do
  echo "== $c" | tee -a "$OUT/result.txt"
  QUOTA_SETS="5,0,0,8;5,0,0,6;5,0,0,4" ./target/release/examples/quota_lab run "$c" 6000 2>&1 | tee -a "$OUT/result.txt" | tail -8
done
