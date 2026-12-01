# The app's optimiser (auto-build's 5-minute refine) with and without sequential halving in
# its additions stage (MSH_HALVING=1), from the app's Session 5 auto-build. Each run ends
# with its own check on fresh games; the halving run should find as much or more. About
# an hour on the owner's PC.
cargo build --release --example opt_run 2>&1 | tail -1
for h in 0 1; do
  echo "== MSH_HALVING=$h" | tee -a "$OUT/result.txt"
  MSH_HALVING=$h ./target/release/examples/opt_run run research/pc_jobs/opt_decks/s5_autobuild.txt refine 2>&1 | tee -a "$OUT/result.txt" | tail -15
done
